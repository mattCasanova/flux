//! Tests of which side of the cursor's row the completion menu
//! stands on, how many rows it has, and which entry is on the first.

use flux_renderer::MenuSide;

use super::{
    MENU_ROWS_ENOUGH, MENU_ROWS_MOST, MenuWhere, menu_first, menu_place, menu_rows, menu_side,
};

#[test]
fn the_menu_stands_above_unless_only_below_has_room_enough() {
    let enough = MENU_ROWS_ENOUGH;
    // Room above: above, however much more there is below.
    assert_eq!(menu_side(12, 0), Some((MenuSide::Above, 12)));
    assert_eq!(menu_side(enough, 40), Some((MenuSide::Above, enough)));
    // A row short of enough, and more below: below.
    assert_eq!(
        menu_side(enough - 1, enough),
        Some((MenuSide::Below, enough))
    );
    assert_eq!(menu_side(0, 1), Some((MenuSide::Below, 1)));
    // Little room on both sides: the side with more, above if equal,
    // with the rows that fit there.
    assert_eq!(menu_side(2, 1), Some((MenuSide::Above, 2)));
    assert_eq!(menu_side(2, 2), Some((MenuSide::Above, 2)));
    assert_eq!(menu_side(1, 0), Some((MenuSide::Above, 1)));
    // Not one row on either side: no menu.
    assert_eq!(menu_side(0, 0), None);
}

#[test]
fn a_list_longer_than_the_menu_gives_a_row_to_its_count() {
    let most = MENU_ROWS_MOST;
    // Every entry drawn: no count.
    assert_eq!(menu_rows(3, 20), (3, false));
    assert_eq!(menu_rows(most, most), (most, false));
    assert_eq!(menu_rows(5, 5), (5, false));
    // More entries than the menu ever has rows: the count under
    // them where it fits, in place of the last row where it does not.
    assert_eq!(menu_rows(30, 20), (most, true));
    assert_eq!(menu_rows(30, most + 1), (most, true));
    assert_eq!(menu_rows(30, most), (most - 1, true));
    // More entries than fit.
    assert_eq!(menu_rows(8, 5), (4, true));
    assert_eq!(menu_rows(8, 2), (1, true));
    // One row: the entry, and the count beside it in the row.
    assert_eq!(menu_rows(8, 1), (1, true));
    assert_eq!(menu_rows(1, 1), (1, false));
}

#[test]
fn the_list_moves_only_as_far_as_shows_the_entry_stood_on() {
    // (first row was, entry stood on) -> first row, with 4 rows of 10.
    let first = |was, stood_on| menu_first(was, stood_on, 4, 10);
    assert_eq!(first(0, 0), 0);
    assert_eq!(first(0, 3), 0, "the last row drawn");
    assert_eq!(first(0, 4), 1, "one past it: one entry comes in");
    assert_eq!(first(1, 9), 6, "wrapped to the last");
    assert_eq!(first(6, 7), 6, "moving up among the rows drawn");
    assert_eq!(first(6, 5), 5, "above the first row: one comes back");
    assert_eq!(first(6, 0), 0, "wrapped to the first");
    // The list got shorter (typing narrowed it): no blank rows.
    assert_eq!(menu_first(6, 1, 4, 5), 1);
    assert_eq!(menu_first(6, 2, 4, 3), 0);
}

#[test]
fn a_history_longer_than_its_panel_says_how_far_back_the_walk_is() {
    let title =
        |stood_on, shown, all| super::history::counted("HISTORY".into(), stood_on, shown, all);
    // Every command is on a row: nothing to add.
    assert_eq!(title(Some(2), 9, 9), "HISTORY");
    assert_eq!(title(None, 9, 3), "HISTORY");
    // The newest of 120 is the last in the list, and is 1.
    assert_eq!(title(Some(119), 9, 120), "HISTORY · 1 of 120");
    assert_eq!(title(Some(117), 9, 120), "HISTORY · 3 of 120");
    assert_eq!(title(Some(0), 9, 120), "HISTORY · 120 of 120");
    // A search with no command stood on yet: how many match.
    assert_eq!(title(None, 9, 40), "HISTORY · 40");
}

#[test]
fn the_menu_keeps_to_its_pane_unless_one_row_is_all_it_has_there() {
    let (pane, clear, window) = (MenuWhere::Pane, MenuWhere::Clear, MenuWhere::Window);
    let above = MenuSide::Above;
    let below = MenuSide::Below;
    // Two rows or more in the pane: the pane, whatever is outside.
    assert_eq!(menu_place((2, 0), (2, 9), (12, 9)), Some((pane, above, 2)));
    assert_eq!(menu_place((7, 0), (7, 0), (7, 0)), Some((pane, above, 7)));
    // One row in the pane, more clear of other panes' lines: there.
    assert_eq!(menu_place((1, 0), (1, 6), (12, 9)), Some((clear, below, 6)));
    // None in the pane: clear of the lines if a row fits there.
    assert_eq!(menu_place((0, 0), (0, 3), (12, 9)), Some((clear, below, 3)));
    assert_eq!(menu_place((0, 0), (0, 1), (12, 9)), Some((clear, below, 1)));
    // One row in the pane and no more clear of the lines: the pane,
    // not over another pane's line for the sake of more rows.
    assert_eq!(menu_place((1, 0), (1, 1), (12, 9)), Some((pane, above, 1)));
    assert_eq!(menu_place((1, 0), (1, 0), (12, 0)), Some((pane, above, 1)));
    // Nowhere but over the other panes: there, before no menu at all.
    assert_eq!(menu_place((0, 0), (0, 0), (5, 0)), Some((window, above, 5)));
    assert_eq!(menu_place((0, 0), (0, 0), (0, 0)), None);
}
