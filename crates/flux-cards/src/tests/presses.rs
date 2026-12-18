//! Presses on the column, each read through the view it was drawn
//! from.

use std::path::PathBuf;

use flux_types::ChangesHit;

use super::{answer_all, changed, column_of, listed, small};
use crate::{Column, Did};

/// Five cards, a to e, with diffs, all in one view.
fn drawn() -> Column {
    let mut column = column_of(&["a", "b", "c", "d", "e"].map(changed));
    answer_all(&mut column, 1_000, 1, |_| small(3));
    let _ignored = column.view(1_000);
    column
}

fn selected(column: &Column) -> String {
    column.cards[column.selected.unwrap()].entry.path.shown()
}

#[test]
fn a_press_on_a_card_selects_it() {
    let mut column = drawn();
    assert_eq!(column.press(ChangesHit::Header(2)), Did::Redraw);
    assert_eq!(selected(&column), "c");
    assert_eq!(column.press(ChangesHit::Header(2)), Did::Nothing);
    assert_eq!(column.press(ChangesHit::Line(3, 4)), Did::Redraw);
    assert_eq!(selected(&column), "d");
    assert_eq!(column.press(ChangesHit::Hunk(4)), Did::Redraw);
    assert_eq!(selected(&column), "e");
    assert_eq!(column.press(ChangesHit::Fold(0)), Did::Redraw);
    assert_eq!(selected(&column), "a");
    assert_eq!(column.press(ChangesHit::More(1)), Did::Redraw);
    assert_eq!(selected(&column), "b");
    assert!(column.cards.iter().all(|card| !card.folded));
}

#[test]
fn a_press_on_a_chevron_folds_its_card_and_selects_it() {
    let mut column = drawn();
    assert_eq!(column.press(ChangesHit::Chevron(3)), Did::Redraw);
    assert_eq!(selected(&column), "d");
    assert!(column.cards[3].folded && column.cards[3].touched);
    let _ignored = column.view(1_000);
    assert_eq!(column.press(ChangesHit::Chevron(3)), Did::Redraw);
    assert!(!column.cards[3].folded);
}

#[test]
fn open_and_copy_path_select_and_hand_the_path_on() {
    let mut column = drawn();
    assert_eq!(
        column.press(ChangesHit::Open(1)),
        Did::Open(PathBuf::from("b"))
    );
    assert_eq!(selected(&column), "b");
    assert_eq!(
        column.press(ChangesHit::CopyPath(2)),
        Did::CopyPath(PathBuf::from("c"))
    );
    assert_eq!(selected(&column), "c");
}

#[test]
fn a_press_on_the_column_or_outside_does_nothing() {
    let mut column = drawn();
    assert_eq!(column.press(ChangesHit::Column), Did::Nothing);
    assert_eq!(column.press(ChangesHit::Outside), Did::Nothing);
    assert_eq!(selected(&column), "a");
}

#[test]
fn a_press_after_a_list_hits_the_card_drawn() {
    let mut column = drawn();
    // A card comes in above b after the view was drawn: number 1 is b.
    let next = ["a", "a2", "b", "c", "d", "e"].map(changed);
    let _ignored = column.listed(listed(&next));
    assert_eq!(
        column.press(ChangesHit::Open(1)),
        Did::Open(PathBuf::from("b"))
    );
    let _ignored = column.view(1_000);
    // c leaves the list before the press on it.
    let _ignored = column.listed(listed(&["a", "a2", "b", "d", "e"].map(changed)));
    assert_eq!(column.press(ChangesHit::Header(3)), Did::Nothing);
    assert_eq!(selected(&column), "b");
}

#[test]
fn a_view_numbers_only_the_cards_on_screen() {
    let mut column = drawn();
    let _ignored = column.wheel(14, 6); // c's row 1: c, then d
    let _ignored = column.view(6);
    assert_eq!(column.drawn.len(), 2);
    assert_eq!(column.press(ChangesHit::Header(1)), Did::Redraw);
    assert_eq!(selected(&column), "d");
}
