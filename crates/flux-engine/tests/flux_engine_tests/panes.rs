use std::time::Instant;

use flux_input::Input;
use flux_keys::Action;
use flux_math::{Point, Rect, Size};
use flux_notices::SHOWN_FOR;
use flux_testlog::{at, logged};
use log::Level;

use crate::drive::{
    Drive as _, IN_THE_RIGHT_PANE, any_moment, chord_of, click, flux, handed, hidden, ids,
    on_a_desk, outline_sides, press, with_tabs,
};

// The main area is from 230 to 1000 across and 34 to 600 down.
#[test]
fn the_split_right_chord_splits_the_main_area_and_outlines_the_new_pane() {
    let mut router = flux();
    assert_eq!(outline_sides(&router), [], "one pane has no outline");
    assert!(press(&mut router, chord_of(Action::SplitRight)));
    assert_eq!(
        outline_sides(&router),
        [
            Rect::new(614.0, 34.0, 386.0, 1.0),
            Rect::new(614.0, 599.0, 386.0, 1.0),
            Rect::new(614.0, 34.0, 1.0, 566.0),
            Rect::new(999.0, 34.0, 1.0, 566.0),
        ],
        "the right half"
    );
    assert_eq!(ids(&router).len(), 1, "a split opens no tab");
}

#[test]
fn the_close_pane_chord_closes_one_pane_of_several_and_the_tab_stays() {
    let mut router = flux();
    router.act(Action::SplitRight);
    assert!(press(&mut router, chord_of(Action::ClosePane)));
    assert_eq!(outline_sides(&router), [], "one pane again");
    assert_eq!(ids(&router).len(), 1);
    assert!(!router.quitting());
    assert!(press(&mut router, chord_of(Action::ClosePane)));
    assert!(router.quitting(), "the last pane of the last tab");
}

#[test]
fn the_close_tab_chord_closes_a_tab_with_all_its_panes() {
    let mut router = with_tabs(2);
    router.act(Action::SplitRight);
    router.act(Action::SplitDown);
    let before = ids(&router);
    assert!(press(&mut router, chord_of(Action::CloseTab)));
    assert_eq!(ids(&router), [before[0]]);
    assert_eq!(outline_sides(&router), [], "the tab left has one pane");
}

#[test]
fn the_split_down_chord_splits_the_pane_in_focus_and_outlines_the_one_below() {
    let mut router = flux();
    assert!(press(&mut router, chord_of(Action::SplitDown)));
    assert_eq!(
        outline_sides(&router),
        [
            Rect::new(230.0, 316.0, 770.0, 1.0),
            Rect::new(230.0, 599.0, 770.0, 1.0),
            Rect::new(230.0, 316.0, 1.0, 284.0),
            Rect::new(999.0, 316.0, 1.0, 284.0),
        ],
        "the lower half"
    );
}

#[test]
fn the_panes_follow_the_sidebar_and_the_window() {
    let mut router = flux();
    router.act(Action::SplitRight);
    router.act(Action::ToggleSidebar);
    assert_eq!(
        outline_sides(&router).first(),
        Some(&Rect::new(499.0, 34.0, 501.0, 1.0)),
        "the main area is the window's whole width"
    );
    router.resize(Size::new(800.0, 400.0), any_moment());
    assert_eq!(
        outline_sides(&router).first(),
        Some(&Rect::new(399.0, 34.0, 401.0, 1.0))
    );
}

#[test]
fn each_tab_keeps_its_own_panes() {
    let mut router = with_tabs(2);
    router.act(Action::SplitRight);
    router.act(Action::PrevTab);
    assert_eq!(outline_sides(&router), [], "the first tab was not split");
    router.act(Action::NextTab);
    assert_eq!(outline_sides(&router).len(), 4);
}

// The left half of the main area, outlined: its right side is on
// the line down the gap, from 608 to 622.
const LEFT_HALF_OUTLINED: [Rect; 4] = [
    Rect::new(230.0, 34.0, 385.0, 1.0),
    Rect::new(230.0, 599.0, 385.0, 1.0),
    Rect::new(230.0, 34.0, 1.0, 566.0),
    Rect::new(614.0, 34.0, 1.0, 566.0),
];
const IN_THE_LEFT_PANE: Point = Point::new(400.0, 300.0);

#[test]
fn an_arrow_with_the_leader_moves_the_focus_to_the_pane_that_way() {
    let mut router = flux();
    router.act(Action::SplitRight);
    let on_the_right = outline_sides(&router);
    assert!(press(&mut router, chord_of(Action::FocusPaneLeft)));
    assert_eq!(outline_sides(&router), LEFT_HALF_OUTLINED);
    let _nothing_lies_that_way = press(&mut router, chord_of(Action::FocusPaneLeft));
    assert_eq!(outline_sides(&router), LEFT_HALF_OUTLINED);
    assert!(press(&mut router, chord_of(Action::FocusPaneRight)));
    assert_eq!(outline_sides(&router), on_the_right);
}

#[test]
fn up_and_down_move_the_focus_between_panes_one_over_the_other() {
    let mut router = flux();
    router.act(Action::SplitDown);
    let below = outline_sides(&router);
    assert!(press(&mut router, chord_of(Action::FocusPaneUp)));
    assert_eq!(
        outline_sides(&router).first(),
        Some(&Rect::new(230.0, 34.0, 770.0, 1.0)),
        "the upper half"
    );
    assert!(press(&mut router, chord_of(Action::FocusPaneDown)));
    assert_eq!(outline_sides(&router), below);
}

// The arrows go by where the panes are drawn, so with the sidebar
// hidden they still find the pane beside.
#[test]
fn the_arrows_go_by_where_the_panes_lie_on_screen() {
    let mut router = hidden();
    router.act(Action::SplitRight);
    router.act(Action::SplitDown);
    router.act(Action::FocusPaneLeft);
    assert_eq!(
        outline_sides(&router).first(),
        Some(&Rect::new(0.0, 34.0, 500.0, 1.0)),
        "the left half of the whole window"
    );
}

// A on the left; on the right, B1 over B2, over C1 beside C2.
// From A, B2 is straighter ahead and C1 is nearer: which is
// nearest turns on the room's shape, so the arrows must go by
// the room the panes are drawn in.
#[test]
fn which_pane_is_nearest_turns_on_the_shape_of_the_panes_room() {
    for (width, the_lower) in [(800.0, false), (1600.0, true)] {
        let mut router = hidden();
        router.resize(Size::new(width, 600.0), any_moment());
        router.act(Action::SplitRight);
        router.act(Action::SplitDown);
        router.act(Action::SplitRight);
        router.act(Action::FocusPaneUp);
        router.act(Action::SplitDown);
        assert!(click(&mut router, Point::new(100.0, 300.0)), "onto A");
        router.act(Action::FocusPaneRight);
        let top = outline_sides(&router)[0].origin.y;
        assert_eq!(
            top > 300.0,
            the_lower,
            "{width} wide: the outline's top is at {top}"
        );
    }
}

#[test]
fn a_split_cuts_the_pane_the_focus_was_moved_to() {
    let mut router = flux();
    router.act(Action::SplitRight);
    router.act(Action::FocusPaneLeft);
    router.act(Action::SplitDown);
    assert_eq!(
        outline_sides(&router).first(),
        Some(&Rect::new(230.0, 316.0, 385.0, 1.0)),
        "the lower left"
    );
}

#[test]
fn a_click_on_a_pane_gives_it_the_focus() {
    let (mut router, _desk) = on_a_desk();
    router.act(Action::SplitRight);
    assert!(click(&mut router, IN_THE_LEFT_PANE));
    assert_eq!(outline_sides(&router), LEFT_HALF_OUTLINED);
    assert!(
        !click(&mut router, IN_THE_LEFT_PANE),
        "it has the focus already: nothing new to draw"
    );
    assert!(click(&mut router, IN_THE_RIGHT_PANE));
    assert_ne!(outline_sides(&router), LEFT_HALF_OUTLINED);
}

#[test]
fn the_pointer_moving_over_the_panes_draws_nothing_new() {
    let mut router = flux();
    router.act(Action::SplitRight);
    assert!(!router.given(Input::PointerMoved(IN_THE_LEFT_PANE)));
    assert!(!router.given(Input::PointerMoved(IN_THE_RIGHT_PANE)));
}

// The main area is 770 wide: halves of 378, then 182, then 84, which
// is under the 164 a pane may be, 20 and a half of the made-up cells.
#[test]
fn a_split_that_would_leave_panes_too_small_is_refused_and_the_log_says_why() {
    let mut router = flux();
    router.act(Action::SplitRight);
    router.act(Action::SplitRight);
    let before = router.drawn();
    let refused = Instant::now();
    let ((), lines) = logged(|| router.run(Action::SplitRight, handed(refused)));
    assert_eq!(
        at(&lines, Level::Warn),
        ["no split: the pane in focus is too small to split"]
    );
    assert_eq!(
        router.draw_list(handed(refused + SHOWN_FOR)),
        before,
        "but for the notice, nothing changed"
    );
    let ((), down) = logged(|| router.act(Action::SplitDown));
    assert!(
        at(&down, Level::Warn).is_empty(),
        "down, it has the room: {down:?}"
    );
}

// A narrow window's main area has no room for two panes side by
// side; made wider, the same pane splits.
#[test]
fn whether_a_pane_can_split_goes_by_the_room_it_has_on_screen() {
    let mut router = flux();
    router.resize(Size::new(500.0, 600.0), any_moment());
    router.act(Action::SplitRight);
    assert_eq!(outline_sides(&router), [], "270 points: 128 each");
    router.act(Action::ToggleSidebar);
    router.act(Action::SplitRight);
    assert_eq!(outline_sides(&router).len(), 4, "500 points: 243 each");
}
