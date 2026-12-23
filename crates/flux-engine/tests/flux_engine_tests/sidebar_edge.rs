use flux_engine::Switchboard;
use flux_input::{Input, PointerShape};
use flux_keys::Action;
use flux_math::{Point, Rect};
use flux_testscene::default_theme;

use crate::drive::{
    Drive as _, IN_THE_MAIN_AREA, LEFT_RELEASE, ON_THE_BUTTON, ON_THE_EDGE, ON_THE_FIRST_ROW, WASH,
    click, flux, hidden, hovered, said, sidebar_drawn, washes, with_tabs,
};

// Where a test does not ask whether the move drew anything.
fn point_at(state: &mut Switchboard, at: Point) {
    let _redrawn = state.given(Input::PointerMoved(at));
}

// With the sidebar's edge held, after a press on it.
fn holding_the_edge() -> Switchboard {
    let mut state = flux();
    assert!(
        !click(&mut state, ON_THE_EDGE),
        "a press alone draws nothing"
    );
    state
}

fn sidebar_width(state: &Switchboard) -> Option<f32> {
    sidebar_drawn(state).map(|sidebar| sidebar.size.width)
}

#[test]
fn the_pointer_is_the_resize_arrows_over_the_sidebars_edge_and_an_arrow_elsewhere() {
    let mut state = flux();
    assert_eq!(state.shape(), PointerShape::Arrow);
    assert!(
        !state.given(Input::PointerMoved(ON_THE_EDGE)),
        "the shape is the window's to show: nothing is drawn"
    );
    assert_eq!(state.shape(), PointerShape::SplitAcross);
    for elsewhere in [IN_THE_MAIN_AREA, ON_THE_FIRST_ROW, ON_THE_BUTTON] {
        point_at(&mut state, elsewhere);
        assert_eq!(state.shape(), PointerShape::Arrow, "{elsewhere:?}");
    }
    point_at(&mut state, ON_THE_EDGE);
    assert!(!state.given(Input::PointerLeft));
    assert_eq!(state.shape(), PointerShape::Arrow, "off the window");
}

#[test]
fn a_hidden_sidebar_has_no_edge_to_take_hold_of() {
    let mut state = hidden();
    assert!(!click(&mut state, ON_THE_EDGE));
    assert_eq!(state.shape(), PointerShape::Arrow);
    assert!(!state.given(Input::PointerMoved(Point::new(400.0, 300.0))));
    state.act(Action::ToggleSidebar);
    assert_eq!(sidebar_width(&state), Some(230.0));
}

#[test]
fn dragging_the_edge_makes_the_sidebar_as_wide_as_where_the_pointer_is() {
    let mut state = holding_the_edge();
    assert_eq!(
        sidebar_width(&state),
        Some(230.0),
        "a press alone moves nothing"
    );
    assert!(state.given(Input::PointerMoved(Point::new(300.4, 310.0))));
    assert_eq!(sidebar_width(&state), Some(300.0));
    let theme = default_theme();
    let main = state
        .drawn()
        .rects()
        .filter(|&(_, color)| color == theme.background)
        .map(|(rect, _)| rect)
        .last();
    assert_eq!(main, Some(Rect::new(300.0, 34.0, 700.0, 566.0)));
    assert!(
        !state.given(Input::PointerMoved(Point::new(299.8, 400.0))),
        "the same whole point draws nothing new"
    );
    assert!(state.given(Input::PointerMoved(Point::new(150.0, 300.0))));
    assert_eq!(sidebar_width(&state), Some(150.0));
}

// What the engine saves: never a width the drag is still passing.
#[test]
fn the_sidebars_width_is_at_rest_only_while_its_edge_is_not_held() {
    let mut state = flux();
    assert_eq!(state.sidebar_width_at_rest(), Some(230.0));
    assert!(!click(&mut state, ON_THE_EDGE));
    assert_eq!(state.sidebar_width_at_rest(), None);
    assert!(state.given(Input::PointerMoved(Point::new(300.0, 300.0))));
    assert_eq!(state.sidebar_width_at_rest(), None);
    assert!(state.given(LEFT_RELEASE));
    assert_eq!(state.sidebar_width_at_rest(), Some(300.0));
}

#[test]
fn a_drag_ended_by_hiding_the_sidebar_or_losing_the_keyboard_leaves_its_width_at_rest() {
    let mut hidden = holding_the_edge();
    assert!(hidden.given(Input::PointerMoved(Point::new(300.0, 300.0))));
    hidden.act(Action::ToggleSidebar);
    assert_eq!(hidden.sidebar_width_at_rest(), Some(300.0));
    let mut unfocused = holding_the_edge();
    assert!(unfocused.given(Input::PointerMoved(Point::new(180.0, 300.0))));
    assert!(unfocused.given(Input::FocusLost));
    assert_eq!(unfocused.sidebar_width_at_rest(), Some(180.0));
}

#[test]
fn a_drag_stops_at_the_narrowest_and_the_widest_a_drag_makes_it() {
    let mut state = holding_the_edge();
    assert!(state.given(Input::PointerMoved(Point::new(5.0, 300.0))));
    assert_eq!(sidebar_width(&state), Some(120.0));
    assert!(state.given(Input::PointerMoved(Point::new(900.0, 300.0))));
    assert_eq!(sidebar_width(&state), Some(480.0));
}

#[test]
fn letting_go_of_the_edge_leaves_the_sidebar_as_wide_as_it_was_dragged() {
    let mut state = holding_the_edge();
    assert!(state.given(Input::PointerMoved(Point::new(300.0, 300.0))));
    assert!(
        state.given(LEFT_RELEASE),
        "what is under the pointer shows again"
    );
    assert_eq!(
        state.shape(),
        PointerShape::SplitAcross,
        "still on the edge"
    );
    assert!(!state.given(Input::PointerMoved(Point::new(500.0, 300.0))));
    assert_eq!(sidebar_width(&state), Some(300.0), "no longer held");
    assert_eq!(state.shape(), PointerShape::Arrow);
    assert!(!state.given(LEFT_RELEASE), "nothing was held");
}

// The drag began on the edge and stays the edge's: nothing asks
// what the pointer crosses on its way.
#[test]
fn a_held_edge_keeps_the_pointer_from_everything_it_crosses() {
    let mut state = with_tabs(2);
    assert!(!click(&mut state, ON_THE_EDGE));
    assert!(state.given(Input::PointerMoved(ON_THE_FIRST_ROW)));
    assert_eq!(hovered(&state), [], "no row is marked under a drag");
    assert_eq!(
        state.shape(),
        PointerShape::SplitAcross,
        "far from the edge"
    );
    point_at(&mut state, ON_THE_BUTTON);
    assert_eq!(said(&state).len(), 3, "the field, two rows, no tooltip");
    assert_eq!(
        washes(&state),
        [WASH],
        "the button's own, for a shown sidebar"
    );
    assert!(state.given(LEFT_RELEASE));
    assert_eq!(
        said(&state).len(),
        5,
        "let go on the button, its tooltip shows"
    );
}

#[test]
fn the_window_losing_the_keyboard_lets_go_of_the_edge() {
    let mut state = holding_the_edge();
    assert!(state.given(Input::FocusLost));
    assert!(!state.given(Input::PointerMoved(Point::new(400.0, 300.0))));
    assert_eq!(sidebar_width(&state), Some(230.0));
    assert!(!state.given(Input::FocusLost), "nothing was held");
}

#[test]
fn the_pointer_leaving_the_window_does_not_let_go_of_the_edge() {
    let mut state = holding_the_edge();
    assert!(!state.given(Input::PointerLeft));
    assert_eq!(state.shape(), PointerShape::SplitAcross);
    assert!(state.given(Input::PointerMoved(Point::new(180.0, 300.0))));
    assert_eq!(sidebar_width(&state), Some(180.0));
}

#[test]
fn hiding_the_sidebar_while_its_edge_is_held_ends_the_drag() {
    let mut state = holding_the_edge();
    state.act(Action::ToggleSidebar);
    assert_eq!(state.shape(), PointerShape::Arrow);
    assert!(!state.given(Input::PointerMoved(Point::new(400.0, 300.0))));
    state.act(Action::ToggleSidebar);
    assert_eq!(sidebar_width(&state), Some(230.0));
}
