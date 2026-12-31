use flux_config::Config;
use flux_drawlist::DrawList;
use flux_keys::Action;
use flux_math::{Point, Size};

use super::{Flux, Home, says};
use crate::drive::PLACEHOLDER;

// The strip at the foot of the window is its last 46 points.
const STRIP_HEIGHT: f32 = 46.0;
// On a screen to the left of the main one, so across is below zero.
const LEFT_AT: Point = Point::new(-1200.0, 80.0);
const LEFT_AS: Size = Size::new(900.0, 640.0);

// Its search field's words are drawn in an open sidebar and nowhere else.
fn shows_the_sidebar(frame: &DrawList) -> bool {
    says(frame, PLACEHOLDER)
}

fn shows_the_strip(frame: &DrawList, window: Size) -> bool {
    let top = window.height - STRIP_HEIGHT;
    frame.rects().any(|(rect, _)| {
        (rect.origin.y - top).abs() < 0.5 && (rect.size.height - STRIP_HEIGHT).abs() < 0.5
    })
}

fn window_opened(flux: &Flux) -> (Size, Option<Point>) {
    (flux.opened_as.size, flux.opened_as.place)
}

fn window_saved(settings: &Config) -> (Size, Option<Point>) {
    (settings.window.size, settings.window.place)
}

// Matt, 2026-12-31: Flux opens at "the exact same position and exact
// same size", and the sidebar and the footer come back as he left them.
#[test]
fn flux_opens_as_it_was_left() {
    let home = Home::new();
    let at_first = Config::default().window.size;

    // A first start: Flux's own size, where the system puts a window,
    // with the sidebar and the strip.
    let mut flux = home.start();
    assert_eq!(window_opened(&flux), (at_first, None));
    let first = flux.frame();
    assert!(shows_the_sidebar(&first) && shows_the_strip(&first, at_first));

    // Their keys are saved at the press: a Flux that is killed has lost
    // nothing.
    flux.press(Action::ToggleSidebar);
    flux.press(Action::ToggleFooter);
    flux.until("the settings file says both are hidden", |_| {
        let says = home.settings();
        !says.sidebar.shown && !says.footer.show
    });

    // The window is not: dragged, it is somewhere new hundreds of times.
    flux.moved_to(LEFT_AT, (900, 640));
    assert_eq!(window_saved(&home.settings()), (at_first, None));
    flux.quit();
    assert_eq!(window_saved(&home.settings()), (LEFT_AS, Some(LEFT_AT)));

    let mut again = home.start();
    assert_eq!(window_opened(&again), (LEFT_AS, Some(LEFT_AT)));
    let as_left = again.frame();
    assert!(!shows_the_sidebar(&as_left), "the sidebar stays hidden");
    assert!(!shows_the_strip(&as_left, LEFT_AS), "and so does the strip");

    // Left as it was found, it changes nothing in the file.
    let before = home.settings_text();
    again.quit();
    assert_eq!(home.settings_text(), before);
}

// With two running, each on the settings the other writes: the last to
// quit is the one the next start opens as, though it never moved.
#[test]
fn of_two_fluxes_the_last_to_quit_is_the_one_the_next_start_opens_as() {
    let home = Home::new();
    let stays = home.start();
    let stayed_at = stays.frame_of_its_window();

    let mut moves = home.start();
    moves.moved_to(LEFT_AT, (900, 640));
    moves.quit();
    assert_eq!(window_saved(&home.settings()), (LEFT_AS, Some(LEFT_AT)));

    stays.quit();
    let next = home.start();
    assert_eq!(window_opened(&next), stayed_at);
}
