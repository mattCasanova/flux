//! A list after a list: what each card keeps, where the top and the
//! selection go, and that no ask's number is lost; and what the column
//! asks of git.

use flux_changes::status::{Letter, Stands};
use flux_types::{ChangeMark, ColumnRow};

use super::{answer_all, changed, column_of, file, headers, key, keyed_rows, listed, path, small};
use crate::build::CardDiff;
use crate::{ColumnKey, Section};

#[test]
fn a_rebuild_keeps_the_anchor_selection_and_folds() {
    let names = ["a", "b", "c", "d", "e", "f", "g"];
    let mut column = column_of(&names.map(changed));
    answer_all(&mut column, 1_000, 1, |_| small(3));
    let _ignored = column.key(ColumnKey::Down, 8);
    let _ignored = column.key(ColumnKey::Toggle, 8); // b folded
    let _ignored = column.key(ColumnKey::Down, 8);
    let _ignored = column.key(ColumnKey::Down, 8); // d selected
    let _ignored = column.key(ColumnKey::Home, 8);
    // a: 7 rows, b: 2 folded, c, d: 6 each; then e's row 3, a line.
    let _ignored = column.wheel(7 + 2 + 6 + 6 + 3, 8);
    let top = keyed_rows(&mut column, 8)[0].clone();
    assert_eq!(top.0, Some(key(Section::NotStaged, "e")));
    assert!(matches!(top.1, ColumnRow::Line { .. }), "{top:?}");

    let mut renamed = file("g2", Stands::Changed(Letter::Renamed));
    renamed.entry.from = Some(path("g"));
    let next = [
        changed("_new"),
        changed("a"),
        changed("b"),
        changed("d"),
        changed("e"),
        changed("f"),
        renamed,
        changed("z"),
    ];
    assert_eq!(column.listed(listed(&next)), Vec::<u64>::new());
    assert_eq!(keyed_rows(&mut column, 8)[0], top);
    // _new: 3 rows (none known), a: 6, b: 2, d: 6, then e's row 3.
    assert_eq!(column.view(8).scroll_row, 3 + 6 + 2 + 6 + 3);
    let headers = headers(&mut column, 100);
    let selected: Vec<&str> = headers
        .iter()
        .filter(|h| h.1)
        .map(|h| h.0.as_str())
        .collect();
    assert_eq!(selected, ["d"]);
    let folded: Vec<&str> = headers
        .iter()
        .filter(|h| h.2)
        .map(|h| h.0.as_str())
        .collect();
    assert_eq!(folded, ["b"]);
}

#[test]
fn a_card_that_moved_section_keeps_its_place() {
    let mut column = column_of(&[changed("a"), changed("b"), changed("c")]);
    answer_all(&mut column, 1_000, 1, |_| small(3));
    let _ignored = column.key(ColumnKey::Down, 8);
    let _ignored = column.key(ColumnKey::Toggle, 8);
    let _ignored = column.wheel(7, 8); // b's header at the top
    let staged = file("b", Stands::Staged(Letter::Modified));
    let _ignored = column.listed(listed(&[changed("a"), staged, changed("c")]));
    let staged_b = key(Section::Staged, "b");
    assert_eq!(column.cards[column.selected.unwrap()].key, staged_b);
    assert!(column.cards[2].folded && column.cards[2].touched);
    // Two rows fit, so the last screen is no lower than b's header.
    let top = keyed_rows(&mut column, 2)[0].clone();
    assert_eq!(top.0, Some(staged_b));
    assert!(matches!(top.1, ColumnRow::Header { .. }), "{top:?}");
}

#[test]
fn a_renamed_card_keeps_its_place() {
    let gone = file("old.txt", Stands::Changed(Letter::Deleted));
    let mut column = column_of(&[gone, file("new.txt", Stands::Untracked)]);
    let _ignored = column.key(ColumnKey::Toggle, 8); // old.txt folded, and selected
    let mut renamed = file("new.txt", Stands::Staged(Letter::Renamed));
    renamed.entry.from = Some(path("old.txt"));
    let _ignored = column.listed(listed(&[changed("a"), renamed]));
    let staged = key(Section::Staged, "new.txt");
    assert_eq!(column.cards[column.selected.unwrap()].key, staged);
    assert!(column.cards[1].folded);
}

#[test]
fn a_selection_whose_card_is_gone_goes_to_its_index_then_the_last() {
    let mut column = column_of(&[changed("a"), changed("b"), changed("c")]);
    let _ignored = column.key(ColumnKey::Down, 8); // b
    let _ignored = column.listed(listed(&[changed("a"), changed("x"), changed("y")]));
    assert_eq!(column.selected, Some(1), "the card at b's index");
    let _ignored = column.key(ColumnKey::Down, 8); // y
    let _ignored = column.listed(listed(&[changed("a"), changed("x")]));
    assert_eq!(column.selected, Some(1), "the last");
    let _ignored = column.listed(listed(&[]));
    assert_eq!(column.selected, None);
    let _ignored = column.listed(listed(&[changed("q")]));
    assert_eq!(column.selected, Some(0));
}

#[test]
fn cards_gone_give_back_their_whos() {
    let both = Stands::Both {
        staged: Letter::Modified,
        changed: Letter::Modified,
    };
    let mut column = column_of(&[changed("a"), changed("b"), changed("c"), file("e", both)]);
    let wants = column.wants(1_000);
    for (who, want) in (1..).zip(&wants.ask) {
        column.asked(&want.card, who);
    }
    let asked: Vec<_> = wants.ask.into_iter().map(|want| want.card).collect();
    assert_eq!(asked[1], key(Section::NotStaged, "b"));
    assert_eq!(asked[3], key(Section::NotStaged, "e"));
    let staged = file("e", Stands::Staged(Letter::Modified));
    let mut gone = column.listed(listed(&[changed("a"), changed("c"), staged]));
    gone.sort_unstable();
    assert_eq!(gone, [2, 4]);
    let mut whos = column.whos();
    whos.sort_unstable();
    assert_eq!(whos, [1, 3, 5]);
}

#[test]
fn a_stale_diff_stays_up_until_the_new_one_comes() {
    let files = [changed("a")];
    let mut column = column_of(&files);
    answer_all(&mut column, 100, 1, |_| small(2));
    let before = column.view(100).rows.clone();
    let _ignored = column.listed(listed(&files));
    assert_eq!(column.view(100).rows, before);
    let want = column.wants(100).ask.remove(0);
    column.asked(&want.card, 10);
    assert_eq!(column.view(100).rows, before);
    assert!(column.diff_is(10, Ok(small(4))));
    let lines = column
        .view(100)
        .rows
        .iter()
        .filter(|row| matches!(row, ColumnRow::Line { .. }))
        .count();
    assert_eq!(lines, 4);
}

#[test]
fn a_list_while_a_diff_is_asked_loses_no_who() {
    let files = [changed("a"), changed("b")];
    let mut column = column_of(&files);
    let wants = column.wants(100);
    column.asked(&wants.ask[0].card, 1);
    column.asked(&wants.ask[1].card, 2);
    assert_eq!(column.listed(listed(&files)), Vec::<u64>::new());
    let mut whos = column.whos();
    whos.sort_unstable();
    assert_eq!(whos, [1, 2]);
    let again = column.wants(100);
    assert_eq!((again.ask.len(), again.forget.len()), (0, 0));
    // The answer to an ask made before the list shows, and is asked
    // once more.
    assert!(column.diff_is(1, Ok(small(2))));
    assert!(column.cards[0].known().is_some());
    let more = column.wants(100).ask;
    assert_eq!(more.len(), 1);
    assert_eq!(more[0].card, key(Section::NotStaged, "a"));
    column.asked(&more[0].card, 3);
    assert!(column.diff_is(3, Ok(small(2))));
    assert!(matches!(column.cards[0].body, CardDiff::Shown(_)));
    assert_eq!(column.wants(100).ask, []);
    assert_eq!(column.whos(), [2]);
}

#[test]
fn wants_names_open_cards_on_screen_at_most_16() {
    let names: Vec<String> = (0..30).map(|at| format!("f{at:02}")).collect();
    let files: Vec<_> = names.iter().map(|name| changed(name)).collect();
    let mut column = column_of(&files);
    // A group row and a header and a gap, then a header and a gap for
    // each card: ten rows hold five cards.
    let few: Vec<_> = column
        .wants(10)
        .ask
        .into_iter()
        .map(|want| want.card)
        .collect();
    let first_five: Vec<_> = names[..5]
        .iter()
        .map(|name| key(Section::NotStaged, name))
        .collect();
    assert_eq!(few, first_five);
    let _ignored = column.key(ColumnKey::Toggle, 10); // f00 folded: not asked
    let wants = column.wants(1_000).ask;
    assert_eq!(wants.len(), 16);
    assert_eq!(wants[0].card, key(Section::NotStaged, "f01"));
    for (who, want) in (1..).zip(&wants) {
        column.asked(&want.card, who);
    }
    assert_eq!(column.wants(1_000).ask, []);
    assert!(column.diff_is(1, Ok(small(1))));
    let next: Vec<_> = column
        .wants(1_000)
        .ask
        .into_iter()
        .map(|want| want.card)
        .collect();
    assert_eq!(next, [key(Section::NotStaged, "f17")]);
}

#[test]
fn a_card_scrolled_into_is_wanted() {
    let files = [changed("a"), changed("b")];
    let mut column = column_of(&files);
    answer_all(&mut column, 1_000, 1, |_| small(20));
    let _ignored = column.wheel(5, 6);
    let _ignored = column.listed(listed(&files));
    let wants: Vec<_> = column
        .wants(6)
        .ask
        .into_iter()
        .map(|want| want.card)
        .collect();
    assert_eq!(wants, [key(Section::NotStaged, "a")]);
}

#[test]
fn a_card_asking_off_screen_is_let_go() {
    let files = [changed("a"), changed("b")];
    let mut column = column_of(&files);
    answer_all(&mut column, 1_000, 1, |_| small(20));
    let _ignored = column.listed(listed(&files));
    let wants = column.wants(6);
    assert_eq!(wants.ask.len(), 1);
    column.asked(&wants.ask[0].card, 7);
    let _ignored = column.wheel(40, 6);
    let wants = column.wants(6);
    assert_eq!(wants.forget, [7]);
    let asked: Vec<_> = wants.ask.into_iter().map(|want| want.card).collect();
    assert_eq!(asked, [key(Section::NotStaged, "b")]);
    assert!(matches!(
        column.cards[0].body,
        CardDiff::NotAsked { stale: Some(_) }
    ));
    assert_eq!(column.whos(), Vec::<u64>::new());
}

#[test]
fn a_diff_for_an_unknown_who_is_refused() {
    let mut column = column_of(&[changed("a")]);
    let before = column.view(10).clone();
    assert!(!column.diff_is(99, Ok(small(1))));
    assert!(matches!(
        column.cards[0].body,
        CardDiff::NotAsked { stale: None }
    ));
    assert_eq!(*column.view(10), before);
}

#[test]
fn an_ask_no_card_can_take_is_handed_back() {
    let mut column = column_of(&[changed("a")]);
    let ((), log) = flux_testlog::logged(|| column.asked(&key(Section::NotStaged, "zzz"), 5));
    assert_eq!(flux_testlog::at(&log, log::Level::Error).len(), 1);
    column.asked(&key(Section::NotStaged, "a"), 6);
    column.asked(&key(Section::NotStaged, "a"), 7);
    let mut whos = column.whos();
    whos.sort_unstable();
    assert_eq!(whos, [5, 6, 7]);
    assert_eq!(column.wants(10).forget, [5, 7]);
    assert_eq!(column.whos(), [6]);
}

#[test]
fn a_shorter_diff_keeps_the_top_in_its_card() {
    let files = [changed("a"), changed("b")];
    let mut column = column_of(&files);
    answer_all(&mut column, 1_000, 1, |_| small(20));
    let _ignored = column.wheel(15, 3); // a's row 15, a line
    let _ignored = column.listed(listed(&files));
    let want = column.wants(3).ask.remove(0);
    assert_eq!(want.card, key(Section::NotStaged, "a"));
    column.asked(&want.card, 9);
    assert!(column.diff_is(9, Ok(small(2))));
    // a has six rows now: its last, the gap, is at the top.
    assert_eq!(column.view(3).scroll_row, 5);
    assert_eq!(keyed_rows(&mut column, 3)[0], (None, ColumnRow::Gap));
}

/// The key and the kind of the top row with `fits` rows.
fn top_of(column: &mut crate::Column, fits: usize) -> (Option<crate::CardKey>, ColumnRow) {
    keyed_rows(column, fits)[0].clone()
}

#[test]
fn a_rebuild_keeps_the_top_when_its_card_gains_or_loses_its_group_row() {
    let both = [changed("a"), changed("b")];
    let alone = [changed("b")];
    let b = Some(key(Section::NotStaged, "b"));
    let mut column = column_of(&both);
    answer_all(&mut column, 1_000, 1, |_| small(3));
    let _ignored = column.wheel(7, 2); // b's header
    for files in [&alone[..], &both[..], &alone[..]] {
        let _ignored = column.listed(listed(files));
        let top = top_of(&mut column, 2);
        assert_eq!(top.0, b, "{} files", files.len());
        assert!(matches!(top.1, ColumnRow::Header { .. }), "{top:?}");
    }
    let _ignored = column.listed(listed(&both));
    let _ignored = column.wheel(3, 2); // b's second line
    let line = top_of(&mut column, 2);
    assert!(matches!(line.1, ColumnRow::Line { .. }), "{line:?}");
    for files in [&alone[..], &both[..]] {
        let _ignored = column.listed(listed(files));
        assert_eq!(top_of(&mut column, 2), line, "{} files", files.len());
    }
}

#[test]
fn a_rename_wins_over_a_new_file_at_the_old_path() {
    let mut column = column_of(&[changed("old.txt")]);
    let _ignored = column.key(ColumnKey::Toggle, 8); // folded, and selected
    let mut renamed = file("new.txt", Stands::Staged(Letter::Renamed));
    renamed.entry.from = Some(path("old.txt"));
    let _ignored = column.listed(listed(&[file("old.txt", Stands::Untracked), renamed]));
    let staged = key(Section::Staged, "new.txt");
    assert_eq!(column.cards[column.selected.unwrap()].key, staged);
    let folded: Vec<bool> = column.cards.iter().map(|card| card.folded).collect();
    assert_eq!(folded, [false, true]);
}

#[test]
fn an_ask_number_a_card_holds_is_refused() {
    let mut column = column_of(&[changed("a"), changed("b")]);
    column.asked(&key(Section::NotStaged, "a"), 1);
    let ((), log) = flux_testlog::logged(|| column.asked(&key(Section::NotStaged, "b"), 1));
    assert_eq!(flux_testlog::at(&log, log::Level::Error).len(), 1);
    assert!(matches!(
        column.cards[1].body,
        CardDiff::NotAsked { stale: None }
    ));
    assert_eq!(column.whos(), [1]);
    assert_eq!(column.wants(10).forget, Vec::<u64>::new());
    assert!(column.diff_is(1, Ok(small(1))));
    assert!(matches!(column.cards[0].body, CardDiff::Shown(_)));
}

#[test]
fn two_files_of_one_key_keep_the_first() {
    let files = [changed("a"), file("a", Stands::Changed(Letter::Deleted))];
    let (column, log) = flux_testlog::logged(|| column_of(&files));
    assert_eq!(flux_testlog::at(&log, log::Level::Error).len(), 1);
    let marks: Vec<ChangeMark> = column.cards.iter().map(|card| card.mark).collect();
    assert_eq!(marks, [ChangeMark::Modified]);
}
