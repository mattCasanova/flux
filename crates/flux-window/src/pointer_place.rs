use flux_math::Point;
use winit::window::Window;

// winit 0.30 gives a drop no place, and sends no move while another
// program's drag is over the window, so the system is asked where the
// pointer is as the drop comes: the drag ended there. This goes when
// winit says the place, as its 0.31 does.
#[cfg(target_os = "macos")]
pub(crate) fn in_window(window: &Window) -> Option<Point> {
    use flux_math::num::f32_from_f64;
    use objc2_app_kit::NSEvent;

    let main_height = window.primary_monitor().map(|main| {
        let size = main.size().to_logical::<f64>(main.scale_factor());
        f32_from_f64(size.height)
    });
    let corner = window.inner_position().ok().map(|corner| {
        let points = corner.to_logical::<f64>(window.scale_factor());
        Point::new(f32_from_f64(points.x), f32_from_f64(points.y))
    });
    let pointer = NSEvent::mouseLocation();
    let pointer = OnScreen {
        x: f32_from_f64(pointer.x),
        up: f32_from_f64(pointer.y),
    };
    from_the_screen(pointer, main_height, corner)
}

#[cfg(not(target_os = "macos"))]
pub(crate) const fn in_window(_window: &Window) -> Option<Point> {
    None
}

// A place as a Mac says it: in points from the main screen's lower left
// corner, upward.
#[cfg(any(target_os = "macos", test))]
#[derive(Clone, Copy, Debug)]
struct OnScreen {
    x: f32,
    up: f32,
}

// `corner` is the window's upper left, in points from the main screen's
// upper left and downward, as winit says a window's place. winit on a Mac
// always says both: without one the drop has no place, and goes where it
// went before a drop had any.
#[cfg(any(target_os = "macos", test))]
fn from_the_screen(
    pointer: OnScreen,
    main_height: Option<f32>,
    corner: Option<Point>,
) -> Option<Point> {
    let Some(main_height) = main_height else {
        log::warn!("no main screen is known: a file dropped has no place");
        return None;
    };
    let Some(corner) = corner else {
        log::warn!("the window says no place of its own: a file dropped has none");
        return None;
    };
    Some(Point::new(
        pointer.x - corner.x,
        main_height - pointer.up - corner.y,
    ))
}

#[cfg(test)]
mod tests {
    use flux_math::Point;
    use flux_testlog::{at, logged};
    use log::Level;

    use super::{OnScreen, from_the_screen};

    const MAIN_HEIGHT: Option<f32> = Some(1000.0);

    // A screen 1000 points tall, a window whose corner is 200 across and
    // 100 down: its upper left is 900 up the screen.
    #[test]
    fn a_place_on_the_screen_is_counted_from_the_windows_corner_downward() {
        let corner = Some(Point::new(200.0, 100.0));
        let at_the_corner = OnScreen {
            x: 200.0,
            up: 900.0,
        };
        assert_eq!(
            from_the_screen(at_the_corner, MAIN_HEIGHT, corner),
            Some(Point::new(0.0, 0.0))
        );
        let inside = OnScreen {
            x: 250.0,
            up: 870.0,
        };
        assert_eq!(
            from_the_screen(inside, MAIN_HEIGHT, corner),
            Some(Point::new(50.0, 30.0))
        );
    }

    // A window on a screen beside or under the main one: the main
    // screen's height is still what up is counted from.
    #[test]
    fn a_window_on_another_screen_is_counted_the_same_way() {
        let corner = Some(Point::new(-1200.0, 1100.0));
        let below_and_left = OnScreen {
            x: -1100.0,
            up: -140.0,
        };
        assert_eq!(
            from_the_screen(below_and_left, MAIN_HEIGHT, corner),
            Some(Point::new(100.0, 40.0))
        );
    }

    #[test]
    fn with_no_main_screen_or_no_place_of_the_windows_there_is_no_place_and_it_is_logged() {
        let pointer = OnScreen { x: 5.0, up: 5.0 };
        let at_the_screens = Some(Point::new(0.0, 0.0));
        for (main_height, corner) in [(None, at_the_screens), (MAIN_HEIGHT, None)] {
            let (place, lines) = logged(|| from_the_screen(pointer, main_height, corner));
            assert_eq!(place, None);
            assert_eq!(at(&lines, Level::Warn).len(), 1, "{lines:?}");
        }
    }
}
