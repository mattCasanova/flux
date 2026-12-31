use flux_math::num::f32_from_f64;
use flux_math::{Point, Rect, Size};
use winit::event_loop::ActiveEventLoop;

use crate::constants::{STRIP_HEIGHT, STRIP_LEAST_ACROSS, STRIP_LEAST_DOWN};

// Each screen there is now, in points, in the space a window's place is
// given in.
pub(crate) fn there_now(event_loop: &ActiveEventLoop) -> Vec<Rect> {
    let screens = event_loop.available_monitors().map(|screen| {
        let scale = screen.scale_factor();
        let corner = screen.position().to_logical::<f64>(scale);
        let size = screen.size().to_logical::<f64>(scale);
        Rect::new(
            f32_from_f64(corner.x),
            f32_from_f64(corner.y),
            f32_from_f64(size.width),
            f32_from_f64(size.height),
        )
    });
    screens.collect()
}

// A place is one to open at only where a person could take hold of the
// window there: some screen holds a part of the strip at its top, which
// is what a window is dragged by. One kept from a screen that has since
// been unplugged is none, and the system places the window. A window a
// person left most of the way off a screen is where they left it.
pub(crate) fn holds_its_strip(screens: &[Rect], place: Point, size: Size) -> bool {
    let strip = Rect::new(place.x, place.y, size.width, STRIP_HEIGHT);
    screens.iter().any(|screen| {
        let held = screen.intersection(strip).size;
        held.width >= STRIP_LEAST_ACROSS && held.height >= STRIP_LEAST_DOWN
    })
}

#[cfg(test)]
mod tests {
    use flux_math::{Point, Rect, Size};

    use super::holds_its_strip;

    const MAIN: Rect = Rect::new(0.0, 0.0, 1512.0, 982.0);
    const TO_ITS_LEFT: Rect = Rect::new(-1920.0, 0.0, 1920.0, 1080.0);
    const WINDOW: Size = Size::new(1200.0, 800.0);

    #[test]
    fn a_place_on_a_screen_there_is_now_is_one_to_open_at() {
        let both = [MAIN, TO_ITS_LEFT];
        assert!(holds_its_strip(&both, Point::new(100.0, 40.0), WINDOW));
        assert!(holds_its_strip(&both, Point::new(-1800.0, 200.0), WINDOW));
        assert!(
            holds_its_strip(&[MAIN], Point::new(1400.0, 900.0), WINDOW),
            "most of the way off, and where it was left"
        );
    }

    #[test]
    fn a_place_on_a_screen_that_is_gone_is_none() {
        assert!(!holds_its_strip(
            &[MAIN],
            Point::new(-1800.0, 200.0),
            WINDOW
        ));
        assert!(!holds_its_strip(&[], Point::new(100.0, 40.0), WINDOW));
    }

    // With less of its strip than a pointer can take hold of, or with its
    // strip above or below every screen, a window could not be moved back.
    #[test]
    fn a_place_whose_strip_cannot_be_taken_hold_of_is_none() {
        assert!(!holds_its_strip(&[MAIN], Point::new(1500.0, 40.0), WINDOW));
        assert!(!holds_its_strip(&[MAIN], Point::new(100.0, -500.0), WINDOW));
        assert!(!holds_its_strip(&[MAIN], Point::new(100.0, 980.0), WINDOW));
    }
}
