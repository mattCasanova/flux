use flux_config::{Config, Footer};
use flux_engine::{Router, StateStart};
use flux_input::{Input, PointerShape};
use flux_keys::{Action, Keymap};
use flux_math::Point;
use flux_mux::Tab;
use flux_testscene::HalfItsSize;

use crate::branches::{Panes, in_folder, prompt};
use crate::drive::{Drive as _, WINDOW, at_any_moment, cells, click, every_pane, start_with};
use crate::fakes::NotingShells;

// The strip is the last 46 points of the window, beside the sidebar's 230. Its
// first button starts 10 in and 5 down.
const ON_THE_FOLDER: Point = Point::new(245.0, 577.0);
const ON_ITS_GROUND: Point = Point::new(990.0, 577.0);
const OVER_THE_STRIP: Point = Point::new(600.0, 300.0);

fn moves(panes: &mut Panes, to: Point) -> bool {
    panes.router.given(Input::PointerMoved(to))
}

// The main area of the default window is 770 by 566, which holds 35 rows of
// 16 points: 32, with the strip's 46 taken from it.
#[test]
fn the_shells_are_told_the_room_the_strip_leaves_them() {
    let told_at_the_start = |show: bool| {
        let (shells, record) = NotingShells::new();
        let sidebar = Config::default().sidebar;
        let start = StateStart {
            footer: Footer { show },
            ..start_with(WINDOW, Keymap::defaults(), sidebar, Box::new(shells))
        };
        let _router = Router::new(start, at_any_moment(&HalfItsSize));
        record.made()[0].size
    };
    assert_eq!(told_at_the_start(true), cells(96, 32));
    assert_eq!(told_at_the_start(false), cells(96, 35));
}

#[test]
fn the_strip_says_where_the_shell_in_focus_is_and_goes_with_it_to_another_folder() {
    let mut panes = Panes::with_the_strip();
    let pane = every_pane(&panes.router)[0];
    assert_eq!(panes.headers(), [""; 0], "its shell has said no folder");
    let asked = panes.asked_by(pane, &[in_folder("/repo"), prompt()].concat());
    assert_eq!(panes.headers(), ["/repo"]);
    assert!(panes.answered(&asked, Some("main")));
    assert_eq!(panes.headers(), ["/repo git:(main)"]);
    assert!(panes.wrote(pane, &in_folder("/Users/someone/src")));
    assert_eq!(
        panes.headers(),
        ["~/src"],
        "its branch is not known until a prompt is drawn there"
    );
}

#[test]
fn the_strip_says_the_pane_in_focus_of_the_tab_in_front() {
    let mut panes = Panes::with_the_strip();
    let first = every_pane(&panes.router)[0];
    panes.writes(first, &[in_folder("/one"), prompt()].concat());
    panes.router.act(Action::NewTab);
    let second = every_pane(&panes.router)[1];
    panes.writes(second, &[in_folder("/two"), prompt()].concat());
    assert_eq!(panes.headers(), ["/two"]);
    panes.router.act(Action::PrevTab);
    assert_eq!(panes.headers(), ["/one"]);
}

// A button shows the pointer on it, and the rest of the strip does not.
#[test]
fn the_pointer_coming_onto_a_button_or_off_it_is_drawn_and_no_other_move_on_the_strip_is() {
    let mut panes = Panes::with_the_strip();
    let pane = every_pane(&panes.router)[0];
    panes.writes(pane, &[in_folder("/repo"), prompt()].concat());
    assert!(!moves(&mut panes, OVER_THE_STRIP));
    assert!(!moves(&mut panes, ON_ITS_GROUND));
    assert!(moves(&mut panes, ON_THE_FOLDER));
    assert!(!moves(&mut panes, Point::new(246.0, 578.0)), "still on it");
    assert!(moves(&mut panes, ON_ITS_GROUND));
    assert_eq!(panes.router.shape(), PointerShape::Arrow);
}

// What a press on a button does comes later: until then it is nobody's.
#[test]
fn a_press_on_the_strip_is_no_panes_and_sends_no_shell_anything() {
    let mut panes = Panes::with_the_strip();
    panes.router.act(Action::SplitDown);
    let [upper, lower] = [0, 1].map(|index| every_pane(&panes.router)[index]);
    panes.writes(lower, &[in_folder("/repo"), prompt()].concat());
    panes.router.act(Action::FocusPaneUp);
    let before = panes.router.drawn();
    for at in [ON_THE_FOLDER, ON_ITS_GROUND] {
        assert!(!click(&mut panes.router, at), "{at:?}");
    }
    assert_eq!(panes.router.drawn(), before);
    let in_focus = panes.router.tabs().current_tab().map(Tab::focus);
    assert_eq!(in_focus, Some(upper));
}
