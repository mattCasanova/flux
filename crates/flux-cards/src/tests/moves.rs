//! The column's keys and the wheel.

use std::path::PathBuf;

use flux_types::ColumnRow;

use super::{answer_all, changed, column_of, headers, key, keyed_rows, small};
use crate::{COLUMN_KEYS, Column, ColumnKey, Did, Section};

/// Five cards (a to e), each with a diff of three lines: a has seven
/// rows (its group's too), the others six; 31 in all.
fn five() -> Column {
    let mut column = column_of(&["a", "b", "c", "d", "e"].map(changed));
    answer_all(&mut column, 1_000, 1, |_| small(3));
    column
}

fn selected(column: &mut Column) -> Vec<String> {
    headers(column, 1_000)
        .into_iter()
        .filter(|header| header.1)
        .map(|header| header.0)
        .collect()
}

fn top(column: &mut Column, fits: usize) -> usize {
    column.view(fits).scroll_row
}

#[test]
fn j_and_down_select_the_next_card_and_bring_its_header_to_the_top() {
    for (name, down, _) in COLUMN_KEYS.iter().filter(|key| key.1 == ColumnKey::Down) {
        let mut column = five();
        assert_eq!(selected(&mut column), ["a"], "{name}");
        assert_eq!(column.key(*down, 8), Did::Redraw);
        assert_eq!(selected(&mut column), ["b"]);
        assert_eq!(top(&mut column, 8), 0, "b's header is on screen");
        let _ignored = column.key(*down, 8);
        assert_eq!(top(&mut column, 8), 13, "c's header comes to the top");
        let _ignored = column.key(ColumnKey::Down, 8);
        let _ignored = column.key(ColumnKey::Down, 8);
        assert_eq!(selected(&mut column), ["e"]);
        assert_eq!(column.key(*down, 8), Did::Nothing, "no card after the last");
    }
}

#[test]
fn k_and_up_select_the_card_before() {
    for (name, up, _) in COLUMN_KEYS.iter().filter(|key| key.1 == ColumnKey::Up) {
        let mut column = five();
        assert_eq!(
            column.key(*up, 8),
            Did::Nothing,
            "{name}: none before the first"
        );
        for _ in 0..4 {
            let _ignored = column.key(ColumnKey::Down, 8);
        }
        assert_eq!(top(&mut column, 8), 23, "e's header on the last screen");
        assert_eq!(column.key(*up, 8), Did::Redraw);
        assert_eq!(selected(&mut column), ["d"]);
        assert_eq!(top(&mut column, 8), 19, "d's header comes down to the top");
        let _ignored = column.key(ColumnKey::Home, 8);
        assert_eq!(column.key(*up, 8), Did::Redraw);
        assert_eq!(selected(&mut column), ["c"]);
        assert_eq!(top(&mut column, 8), 13, "c's header comes up to the top");
    }
}

#[test]
fn space_left_and_right_fold_and_unfold() {
    let mut column = five();
    let collapsed = |column: &mut Column| headers(column, 1_000)[0].2;
    assert_eq!(column.key(ColumnKey::Toggle, 8), Did::Redraw);
    assert!(collapsed(&mut column) && column.cards[0].touched);
    assert_eq!(column.view(1_000).content_rows, 31 - 4);
    assert_eq!(column.key(ColumnKey::Toggle, 8), Did::Redraw);
    assert!(!collapsed(&mut column));
    assert_eq!(column.key(ColumnKey::Unfold, 8), Did::Nothing);
    assert_eq!(column.key(ColumnKey::Fold, 8), Did::Redraw);
    assert!(collapsed(&mut column));
    assert_eq!(column.key(ColumnKey::Fold, 8), Did::Nothing);
    assert_eq!(column.key(ColumnKey::Unfold, 8), Did::Redraw);
    assert!(!collapsed(&mut column));
    let space: Vec<_> = COLUMN_KEYS.iter().map(|key| (key.0, key.1)).collect();
    assert!(space.contains(&("Space", ColumnKey::Toggle)));
    assert!(space.contains(&("Left", ColumnKey::Fold)));
    assert!(space.contains(&("Right", ColumnKey::Unfold)));
}

#[test]
fn page_keys_move_a_screen_less_one_row() {
    let mut column = five();
    assert_eq!(column.key(ColumnKey::PageDown, 8), Did::Redraw);
    assert_eq!(top(&mut column, 8), 7);
    let _ignored = column.key(ColumnKey::PageDown, 8);
    let _ignored = column.key(ColumnKey::PageDown, 8);
    assert_eq!(top(&mut column, 8), 21);
    assert_eq!(column.key(ColumnKey::PageDown, 8), Did::Redraw);
    assert_eq!(top(&mut column, 8), 23, "the last screen");
    assert_eq!(column.key(ColumnKey::PageDown, 8), Did::Nothing);
    let _ignored = column.key(ColumnKey::PageUp, 8);
    assert_eq!(top(&mut column, 8), 16);
    let _ignored = column.key(ColumnKey::PageUp, 8);
    let _ignored = column.key(ColumnKey::PageUp, 8);
    assert_eq!(top(&mut column, 8), 2);
    let _ignored = column.key(ColumnKey::PageUp, 8);
    assert_eq!(top(&mut column, 8), 0);
    assert_eq!(column.key(ColumnKey::PageUp, 8), Did::Nothing);
    let _ignored = column.key(ColumnKey::PageDown, 1);
    assert_eq!(top(&mut column, 1), 1, "one row fits: a row a page");
}

#[test]
fn line_keys_move_one_row() {
    let mut column = five();
    assert_eq!(column.key(ColumnKey::LineUp, 8), Did::Nothing);
    assert_eq!(column.key(ColumnKey::LineDown, 8), Did::Redraw);
    assert_eq!(top(&mut column, 8), 1);
    let _ignored = column.key(ColumnKey::LineDown, 8);
    let _ignored = column.key(ColumnKey::LineUp, 8);
    assert_eq!(top(&mut column, 8), 1);
    assert!(!COLUMN_KEYS.iter().any(|key| matches!(
        key.1,
        ColumnKey::LineDown | ColumnKey::LineUp | ColumnKey::PageDown | ColumnKey::PageUp
    )));
}

#[test]
fn home_and_end_go_to_the_top_and_the_last_screen() {
    let mut column = five();
    assert_eq!(column.key(ColumnKey::End, 8), Did::Redraw);
    assert_eq!(top(&mut column, 8), 31 - 8);
    assert_eq!(column.key(ColumnKey::End, 8), Did::Nothing);
    assert_eq!(column.key(ColumnKey::Home, 8), Did::Redraw);
    assert_eq!(top(&mut column, 8), 0);
}

#[test]
fn enter_and_o_open_c_copies_r_asks_again_and_escape_goes_back() {
    let mut column = five();
    let _ignored = column.key(ColumnKey::Down, 8);
    let did = |name: &str| COLUMN_KEYS.iter().find(|key| key.0 == name).unwrap().1;
    let b = PathBuf::from("b");
    for name in ["Enter", "o"] {
        assert_eq!(column.key(did(name), 8), Did::Open(b.clone()), "{name}");
    }
    assert_eq!(column.key(did("c"), 8), Did::CopyPath(b));
    assert_eq!(column.key(did("r"), 8), Did::Refresh);
    assert_eq!(column.key(did("Esc"), 8), Did::Back);
    let mut empty = column_of(&[]);
    assert_eq!(empty.key(ColumnKey::Open, 8), Did::Nothing);
    assert_eq!(empty.key(ColumnKey::CopyPath, 8), Did::Nothing);
}

#[test]
fn the_wheel_clamps() {
    let mut column = five();
    assert_eq!(column.wheel(-3, 8), Did::Nothing);
    assert_eq!(column.wheel(5, 8), Did::Redraw);
    assert_eq!(top(&mut column, 8), 5);
    assert_eq!(column.wheel(-2, 8), Did::Redraw);
    assert_eq!(top(&mut column, 8), 3);
    assert_eq!(column.wheel(1_000, 8), Did::Redraw);
    assert_eq!(top(&mut column, 8), 23);
    assert_eq!(column.wheel(1, 8), Did::Nothing);
    assert_eq!(column.wheel(-1_000, 8), Did::Redraw);
    assert_eq!(top(&mut column, 8), 0);
}

#[test]
fn scroll_stops_at_the_last_screen() {
    let mut column = five();
    let _ignored = column.wheel(25, 8);
    assert_eq!(top(&mut column, 8), 23);
    assert_eq!(column.view(8).rows.len(), 8);
    // A taller room: the anchor holds, the top shows the last screen.
    assert_eq!(top(&mut column, 20), 11);
    assert_eq!(top(&mut column, 40), 0, "a column shorter than its room");
    assert_eq!(column.view(40).rows.len(), 31);
    let mut short = column_of(&[changed("a")]);
    assert_eq!(short.wheel(3, 8), Did::Nothing);
    assert_eq!(short.key(ColumnKey::End, 8), Did::Nothing);
    assert_eq!(short.key(ColumnKey::PageDown, 8), Did::Nothing);
    assert_eq!(top(&mut short, 8), 0);
}

#[test]
fn with_no_room_keys_and_the_wheel_do_nothing() {
    let mut column = five();
    let moving = [
        ColumnKey::Down,
        ColumnKey::Up,
        ColumnKey::Toggle,
        ColumnKey::Fold,
        ColumnKey::Unfold,
        ColumnKey::PageDown,
        ColumnKey::PageUp,
        ColumnKey::LineDown,
        ColumnKey::LineUp,
        ColumnKey::Home,
        ColumnKey::End,
    ];
    for key in moving {
        assert_eq!(column.key(key, 0), Did::Nothing, "{key:?}");
    }
    assert_eq!(column.wheel(3, 0), Did::Nothing);
    assert_eq!(column.view(0).rows, []);
    assert_eq!(column.wants(0).ask, []);
    assert_eq!(column.key(ColumnKey::Back, 0), Did::Back);
}

#[test]
fn folding_the_card_at_the_top_puts_its_header_there() {
    let mut column = five();
    let _ignored = column.key(ColumnKey::Down, 3);
    let _ignored = column.wheel(3, 3); // b's row 3, a line
    let top_before = keyed_rows(&mut column, 3)[0].clone();
    assert!(matches!(top_before.1, ColumnRow::Line { .. }));
    let _ignored = column.key(ColumnKey::Toggle, 3);
    let top_after = keyed_rows(&mut column, 3)[0].clone();
    assert_eq!(top_after.0, Some(key(Section::NotStaged, "b")));
    assert!(
        matches!(top_after.1, ColumnRow::Header { .. }),
        "{top_after:?}"
    );
}
