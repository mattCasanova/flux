use flux_math::num::f32_from_f64;
use flux_math::{Point, Rect, Size};
use winit::event_loop::ActiveEventLoop;
use winit::monitor::MonitorHandle;

use crate::constants::{STRIP_HEIGHT, STRIP_LEAST_ACROSS, STRIP_LEAST_DOWN};

// The screens there are now, in points, in the space a window's place is
// given in. The main one is where the system puts a window that asks
// for no place; none where the system does not say which it is.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Screens {
    pub(crate) all: Vec<Rect>,
    pub(crate) main: Option<Rect>,
}

pub(crate) fn there_now(event_loop: &ActiveEventLoop) -> Screens {
    Screens {
        all: event_loop
            .available_monitors()
            .map(|screen| in_points(&screen))
            .collect(),
        main: event_loop
            .primary_monitor()
            .map(|screen| in_points(&screen)),
    }
}

fn in_points(screen: &MonitorHandle) -> Rect {
    let scale = screen.scale_factor();
    let corner = screen.position().to_logical::<f64>(scale);
    let size = screen.size().to_logical::<f64>(scale);
    Rect::new(
        f32_from_f64(corner.x),
        f32_from_f64(corner.y),
        f32_from_f64(size.width),
        f32_from_f64(size.height),
    )
}

// Where a window opens and how large, from where it was left and the
// screens there are now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Opens {
    pub(crate) size: Size,
    // None: the system places it.
    pub(crate) place: Option<Point>,
}

// As it was left, where a person could take hold of it there, and no
// larger than the screen it opens on: one left on a large screen that
// has since been unplugged would open past the edges of a small one,
// its corners out of reach.
pub(crate) fn opens(screens: &Screens, size: Size, place: Option<Point>) -> Opens {
    let kept = place.and_then(|place| {
        let screen = holding(&screens.all, place, size)?;
        let fitted = fitted(size, screen);
        // Its strip is no wider than the window, and a narrower one may
        // reach no screen.
        holding(&screens.all, place, fitted).map(|_| Opens {
            size: fitted,
            place: Some(place),
        })
    });
    let opens = kept.unwrap_or_else(|| {
        if place.is_some() {
            log::info!("no screen holds the place the window was left at: the system places it");
        }
        Opens {
            size: screens.main.map_or(size, |main| fitted(size, main)),
            place: None,
        }
    });
    if opens.size != size {
        log::info!("the window was left larger than the screen it opens on: it opens no larger");
    }
    opens
}

const fn fitted(size: Size, screen: Rect) -> Size {
    Size::new(
        size.width.min(screen.size.width),
        size.height.min(screen.size.height),
    )
}

// A place is one to open at only where a person could take hold of the
// window there: some screen holds a part of the strip at its top, which
// is what a window is dragged by. One kept from a screen that has since
// been unplugged is none, and the system places the window. A window a
// person left most of the way off a screen is where they left it.
// Of several, the screen that holds the most of the strip.
fn holding(screens: &[Rect], place: Point, size: Size) -> Option<Rect> {
    let strip = Rect::new(place.x, place.y, size.width, STRIP_HEIGHT);
    let held = |screen: &Rect| screen.intersection(strip).size;
    screens
        .iter()
        .filter(|screen| {
            let held = held(screen);
            held.width >= STRIP_LEAST_ACROSS && held.height >= STRIP_LEAST_DOWN
        })
        .max_by(|one, other| held(one).width.total_cmp(&held(other).width))
        .copied()
}

#[cfg(test)]
mod tests {
    use flux_math::{Point, Rect, Size};
    use flux_testlog::{at, logged};
    use log::Level;

    use super::{Opens, Screens, holding, opens};

    const MAIN: Rect = Rect::new(0.0, 0.0, 1512.0, 982.0);
    const TO_ITS_LEFT: Rect = Rect::new(-1920.0, 0.0, 1920.0, 1080.0);
    const WINDOW: Size = Size::new(1200.0, 800.0);

    fn held(screens: &[Rect], place: Point) -> Option<Rect> {
        holding(screens, place, WINDOW)
    }

    fn only_the_main() -> Screens {
        Screens {
            all: vec![MAIN],
            main: Some(MAIN),
        }
    }

    #[test]
    fn a_place_on_a_screen_there_is_now_is_one_to_open_at() {
        let both = [MAIN, TO_ITS_LEFT];
        assert_eq!(held(&both, Point::new(100.0, 40.0)), Some(MAIN));
        assert_eq!(held(&both, Point::new(-1800.0, 200.0)), Some(TO_ITS_LEFT));
        assert_eq!(
            held(&both, Point::new(-300.0, 200.0)),
            Some(MAIN),
            "across both: the one that holds the most of it"
        );
        assert_eq!(
            held(&[MAIN], Point::new(1400.0, 900.0)),
            Some(MAIN),
            "most of the way off, and where it was left"
        );
    }

    #[test]
    fn a_place_on_a_screen_that_is_gone_is_none() {
        assert_eq!(held(&[MAIN], Point::new(-1800.0, 200.0)), None);
        assert_eq!(held(&[], Point::new(100.0, 40.0)), None);
    }

    // With less of its strip than a pointer can take hold of, or with its
    // strip above or below every screen, a window could not be moved back.
    #[test]
    fn a_place_whose_strip_cannot_be_taken_hold_of_is_none() {
        assert_eq!(held(&[MAIN], Point::new(1500.0, 40.0)), None);
        assert_eq!(held(&[MAIN], Point::new(100.0, -500.0)), None);
        assert_eq!(held(&[MAIN], Point::new(100.0, 980.0)), None);
    }

    #[test]
    fn a_window_opens_as_it_was_left_where_a_screen_holds_it_and_says_nothing() {
        let place = Some(Point::new(100.0, 40.0));
        let (opens, said) = logged(|| opens(&only_the_main(), WINDOW, place));
        assert_eq!(
            opens,
            Opens {
                size: WINDOW,
                place
            }
        );
        assert_eq!(at(&said, Level::Info), [""; 0]);
    }

    #[test]
    fn a_window_left_on_a_screen_that_is_gone_is_placed_by_the_system_and_fits_the_main_one() {
        let left_at = Some(Point::new(-1800.0, 20.0));
        let large = Size::new(1900.0, 1060.0);
        let (opens, said) = logged(|| opens(&only_the_main(), large, left_at));
        assert_eq!(
            opens,
            Opens {
                size: MAIN.size,
                place: None
            }
        );
        assert_eq!(
            at(&said, Level::Info),
            [
                "no screen holds the place the window was left at: the system places it",
                "the window was left larger than the screen it opens on: it opens no larger"
            ]
        );
    }

    // Kept at its place: a window a person left partly past an edge is
    // where they left it.
    #[test]
    fn a_window_larger_than_the_screen_that_holds_it_opens_no_larger_at_its_place() {
        let place = Some(Point::new(200.0, 30.0));
        let opens = opens(&only_the_main(), Size::new(1900.0, 1060.0), place);
        assert_eq!(
            opens,
            Opens {
                size: MAIN.size,
                place
            }
        );
    }

    // Reaching the main screen from the left by its far end alone: made
    // to fit, it would reach no screen at all.
    #[test]
    fn a_window_that_would_reach_no_screen_once_it_fits_is_placed_by_the_system() {
        let wide = Size::new(1900.0, 800.0);
        let opens = opens(&only_the_main(), wide, Some(Point::new(-1800.0, 30.0)));
        assert_eq!(
            opens,
            Opens {
                size: Size::new(MAIN.size.width, 800.0),
                place: None
            }
        );
    }

    // Wayland names no main screen: the size is as it was left.
    #[test]
    fn with_no_main_screen_named_a_window_with_no_place_opens_at_its_size() {
        let screens = Screens {
            all: vec![MAIN],
            main: None,
        };
        let large = Size::new(1900.0, 1060.0);
        assert_eq!(
            opens(&screens, large, None),
            Opens {
                size: large,
                place: None
            }
        );
    }
}
