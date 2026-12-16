//! Tests of which side of the cursor's row the completion menu
//! stands on.

use flux_renderer::MenuSide;

use super::{MENU_ROWS_ENOUGH, menu_side};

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
