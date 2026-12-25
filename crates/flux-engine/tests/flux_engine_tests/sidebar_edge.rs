use flux_engine::Router;
use flux_input::{Input, PointerShape};
use flux_keys::Action;
use flux_math::{Point, Rect};
use flux_testscene::default_theme;

use crate::drive::{
    Drive as _, IN_THE_MAIN_AREA, LEFT_RELEASE, ON_THE_BUTTON, ON_THE_EDGE, ON_THE_FIRST_ROW, WASH,
    click, flux, hidden, hovered, said, sidebar_drawn, washes, with_tabs,
};

// Where a test does not ask whether the move drew anything.
fn point_at(router: &mut Router, at: Point) {
    let _redrawn = router.given(Input::PointerMoved(at));
}

// With the sidebar's edge held, after a press on it.
fn holding_the_edge() -> Router {
    let mut router = flux();
    assert!(
        !click(&mut router, ON_THE_EDGE),
        "a press alone draws nothing"
    );
    router
}

fn sidebar_width(router: &Router) -> Option<f32> {
    sidebar_drawn(router).map(|sidebar| sidebar.size.width)
}

#[test]
fn the_pointer_is_the_resize_arrows_over_the_sidebars_edge_and_an_arrow_elsewhere() {
    let mut router = flux();
    assert_eq!(router.shape(), PointerShape::Arrow);
    assert!(
        !router.given(Input::PointerMoved(ON_THE_EDGE)),
        "the shape is the window's to show: nothing is drawn"
    );
    assert_eq!(router.shape(), PointerShape::SplitAcross);
    for elsewhere in [IN_THE_MAIN_AREA, ON_THE_FIRST_ROW, ON_THE_BUTTON] {
        point_at(&mut router, elsewhere);
        assert_eq!(router.shape(), PointerShape::Arrow, "{elsewhere:?}");
    }
    point_at(&mut router, ON_THE_EDGE);
    assert!(!router.given(Input::PointerLeft));
    assert_eq!(router.shape(), PointerShape::Arrow, "off the window");
}

#[test]
fn a_hidden_sidebar_has_no_edge_to_take_hold_of() {
    let mut router = hidden();
    assert!(!click(&mut router, ON_THE_EDGE));
    assert_eq!(router.shape(), PointerShape::Arrow);
    assert!(!router.given(LEFT_RELEASE));
    assert!(!router.given(Input::PointerMoved(Point::new(400.0, 300.0))));
    router.act(Action::ToggleSidebar);
    assert_eq!(sidebar_width(&router), Some(230.0));
}

#[test]
fn dragging_the_edge_makes_the_sidebar_as_wide_as_where_the_pointer_is() {
    let mut router = holding_the_edge();
    assert_eq!(
        sidebar_width(&router),
        Some(230.0),
        "a press alone moves nothing"
    );
    assert!(router.given(Input::PointerMoved(Point::new(300.4, 310.0))));
    assert_eq!(sidebar_width(&router), Some(300.0));
    let theme = default_theme();
    let main = router
        .drawn()
        .rects()
        .filter(|&(_, color)| color == theme.background)
        .map(|(rect, _)| rect)
        .find(|rect| rect.origin.x > 0.0);
    assert_eq!(main, Some(Rect::new(300.0, 34.0, 700.0, 566.0)));
    assert!(
        !router.given(Input::PointerMoved(Point::new(299.8, 400.0))),
        "the same whole point draws nothing new"
    );
    assert!(router.given(Input::PointerMoved(Point::new(150.0, 300.0))));
    assert_eq!(sidebar_width(&router), Some(150.0));
}

// What the engine saves: never a width the drag is still passing.
#[test]
fn the_sidebars_width_is_at_rest_only_while_its_edge_is_not_held() {
    let mut router = flux();
    assert_eq!(router.sidebar_width_at_rest(), Some(230.0));
    assert!(!click(&mut router, ON_THE_EDGE));
    assert_eq!(router.sidebar_width_at_rest(), None);
    assert!(router.given(Input::PointerMoved(Point::new(300.0, 300.0))));
    assert_eq!(router.sidebar_width_at_rest(), None);
    assert!(router.given(LEFT_RELEASE));
    assert_eq!(router.sidebar_width_at_rest(), Some(300.0));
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
    let mut router = holding_the_edge();
    assert!(router.given(Input::PointerMoved(Point::new(5.0, 300.0))));
    assert_eq!(sidebar_width(&router), Some(120.0));
    assert!(router.given(Input::PointerMoved(Point::new(900.0, 300.0))));
    assert_eq!(sidebar_width(&router), Some(480.0));
}

#[test]
fn letting_go_of_the_edge_leaves_the_sidebar_as_wide_as_it_was_dragged() {
    let mut router = holding_the_edge();
    assert!(router.given(Input::PointerMoved(Point::new(300.0, 300.0))));
    assert!(
        router.given(LEFT_RELEASE),
        "what is under the pointer shows again"
    );
    assert_eq!(
        router.shape(),
        PointerShape::SplitAcross,
        "still on the edge"
    );
    assert!(!router.given(Input::PointerMoved(Point::new(500.0, 300.0))));
    assert_eq!(sidebar_width(&router), Some(300.0), "no longer held");
    assert_eq!(router.shape(), PointerShape::Arrow);
    assert!(!router.given(LEFT_RELEASE), "nothing was held");
}

// The drag began on the edge and stays the edge's: nothing asks
// what the pointer crosses on its way.
#[test]
fn a_held_edge_keeps_the_pointer_from_everything_it_crosses() {
    let mut router = with_tabs(2);
    assert!(!click(&mut router, ON_THE_EDGE));
    assert!(router.given(Input::PointerMoved(ON_THE_FIRST_ROW)));
    assert_eq!(hovered(&router), [], "no row is marked under a drag");
    assert_eq!(
        router.shape(),
        PointerShape::SplitAcross,
        "far from the edge"
    );
    point_at(&mut router, ON_THE_BUTTON);
    assert_eq!(said(&router).len(), 3, "the field, two rows, no tooltip");
    assert_eq!(
        washes(&router),
        [WASH],
        "the button's own, for a shown sidebar"
    );
    assert!(router.given(LEFT_RELEASE));
    assert_eq!(
        said(&router).len(),
        5,
        "let go on the button, its tooltip shows"
    );
}

#[test]
fn the_window_losing_the_keyboard_lets_go_of_the_edge() {
    let mut router = holding_the_edge();
    assert!(router.given(Input::FocusLost));
    assert!(!router.given(Input::PointerMoved(Point::new(400.0, 300.0))));
    assert_eq!(sidebar_width(&router), Some(230.0));
    assert!(!router.given(Input::FocusLost), "nothing was held");
}

#[test]
fn the_pointer_leaving_the_window_does_not_let_go_of_the_edge() {
    let mut router = holding_the_edge();
    assert!(!router.given(Input::PointerLeft));
    assert_eq!(router.shape(), PointerShape::SplitAcross);
    assert!(router.given(Input::PointerMoved(Point::new(180.0, 300.0))));
    assert_eq!(sidebar_width(&router), Some(180.0));
}

#[test]
fn hiding_the_sidebar_while_its_edge_is_held_ends_the_drag() {
    let mut router = holding_the_edge();
    router.act(Action::ToggleSidebar);
    assert_eq!(router.shape(), PointerShape::Arrow);
    assert!(!router.given(Input::PointerMoved(Point::new(400.0, 300.0))));
    router.act(Action::ToggleSidebar);
    assert_eq!(sidebar_width(&router), Some(230.0));
}
