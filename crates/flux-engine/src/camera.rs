use flux_font::{CellSize, Font, Measure};
use flux_input::{Dropped, Input, Wheel};
use flux_math::{Rect, Size};

// How Flux's points lie on the window's: `zoom` of the window's to each,
// the old Flux's `ui_scale` (`[ui] font_size`). The router and the views
// lay everything out in Flux's points and never meet the window's, but
// for the title bar (`Root`). The engine turns what comes from the
// window into Flux's points here, and what goes to the window and the
// renderer back (`DrawList::zoomed`). At a zoom of one nothing changes,
// to the last bit. Public for whoever draws a router with no engine
// (the `picture` example).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    zoom: f32,
}

impl Camera {
    #[must_use]
    pub const fn new(zoom: f32) -> Self {
        Self { zoom }
    }

    #[must_use]
    pub const fn zoom(self) -> f32 {
        self.zoom
    }

    // The window's size, in Flux's points.
    #[must_use]
    pub fn size(self, window: Size) -> Size {
        Size::new(window.width / self.zoom, window.height / self.zoom)
    }

    // An input whose places and lengths are the window's.
    #[must_use]
    pub fn input(self, input: Input) -> Input {
        match input {
            Input::PointerMoved(at) => Input::PointerMoved(at.scaled(self.zoom.recip())),
            Input::Dropped(dropped) => Input::Dropped(Dropped {
                at: dropped.at.map(|at| at.scaled(self.zoom.recip())),
                ..dropped
            }),
            Input::Wheel(Wheel::Distance { x, y }) => Input::Wheel(Wheel::Distance {
                x: x / self.zoom,
                y: y / self.zoom,
            }),
            other @ (Input::Key(_)
            | Input::Modifiers(_)
            | Input::Composing(_)
            | Input::Composed(_)
            | Input::PointerLeft
            | Input::Button { .. }
            | Input::Wheel(Wheel::Lines { .. })
            | Input::FocusGained
            | Input::FocusLost
            | Input::Shown
            | Input::Hidden
            | Input::Scale(_)
            | Input::QuitRequested) => other,
        }
    }

    // A place the router gave, in the window's points.
    #[must_use]
    pub fn on_the_window(self, rect: Rect) -> Rect {
        rect.scaled(self.zoom)
    }

    #[must_use]
    pub const fn lens(self, text: &dyn Measure) -> Lens<'_> {
        Lens {
            text,
            zoom: self.zoom,
        }
    }
}

// Text measured for a layout in Flux's points. A line of text is drawn
// `zoom` times its size, so it is measured at that size and told in
// Flux's points. The terminal's cell keeps its size on the window, as
// the old Flux's did: it is as many of the window's points as ever, and
// so fewer or more of Flux's.
#[derive(Clone, Copy, Debug)]
pub struct Lens<'a> {
    text: &'a dyn Measure,
    zoom: f32,
}

impl Lens<'_> {
    #[must_use]
    pub const fn zoom(&self) -> f32 {
        self.zoom
    }

    fn drawn(&self, font: Font) -> Font {
        Font {
            size: font.size * self.zoom,
            ..font
        }
    }
}

impl Measure for Lens<'_> {
    fn width(&self, content: &str, font: Font) -> f32 {
        self.text.width(content, self.drawn(font)) / self.zoom
    }

    fn cell(&self, size: f32) -> CellSize {
        let cell = self.text.cell(size);
        CellSize {
            width: cell.width / self.zoom,
            height: cell.height / self.zoom,
        }
    }

    fn line_height(&self, font: Font) -> f32 {
        self.text.line_height(self.drawn(font)) / self.zoom
    }
}

#[cfg(test)]
mod tests {
    use flux_font::{CellSize, Face, Font, Measure, Weight};
    use std::path::PathBuf;

    use flux_input::{Dropped, Input, Wheel};
    use flux_math::{Point, Rect, Size};

    use super::Camera;

    // A letter is half its font's size wide, a line as tall as its font,
    // and a cell 8 by 16 at any size.
    #[derive(Debug)]
    struct Plain;

    impl Measure for Plain {
        fn width(&self, content: &str, font: Font) -> f32 {
            f32::from(u8::try_from(content.len()).unwrap_or(u8::MAX)) * font.size / 2.0
        }

        fn cell(&self, _size: f32) -> CellSize {
            CellSize {
                width: 8.0,
                height: 16.0,
            }
        }

        fn line_height(&self, font: Font) -> f32 {
            font.size
        }
    }

    const TWICE: Camera = Camera::new(2.0);
    const LABEL: Font = Font::ui(13.0, Weight::Regular);

    #[test]
    fn a_line_is_measured_as_large_as_it_is_drawn_and_a_cell_keeps_its_size_on_the_window() {
        let lens = TWICE.lens(&Plain);
        let mono = Font {
            face: Face::Mono,
            ..LABEL
        };
        // Drawn at 26 points, where four letters are 52 wide: 26 of Flux's.
        for font in [LABEL, mono] {
            assert!((lens.width("four", font) - 26.0).abs() < f32::EPSILON);
            assert!((lens.line_height(font) - 13.0).abs() < f32::EPSILON);
        }
        let cell = lens.cell(14.0);
        assert!((cell.width - 4.0).abs() < f32::EPSILON);
        assert!((cell.height - 8.0).abs() < f32::EPSILON);
        assert!((lens.zoom() - 2.0).abs() < f32::EPSILON);
    }

    #[test]
    fn what_comes_from_the_window_is_turned_into_fluxs_points_and_what_goes_to_it_back() {
        assert_eq!(
            TWICE.size(Size::new(1000.0, 600.0)),
            Size::new(500.0, 300.0)
        );
        assert_eq!(
            TWICE.input(Input::PointerMoved(Point::new(90.0, 17.0))),
            Input::PointerMoved(Point::new(45.0, 8.5))
        );
        let dropped = |at| {
            Input::Dropped(Dropped {
                file: PathBuf::from("/tmp/one"),
                at,
            })
        };
        assert_eq!(
            TWICE.input(dropped(Some(Point::new(90.0, 17.0)))),
            dropped(Some(Point::new(45.0, 8.5)))
        );
        assert_eq!(TWICE.input(dropped(None)), dropped(None));
        assert_eq!(
            TWICE.input(Input::Wheel(Wheel::Distance { x: 4.0, y: -32.0 })),
            Input::Wheel(Wheel::Distance { x: 2.0, y: -16.0 })
        );
        let notches = Input::Wheel(Wheel::Lines { x: 0.0, y: 3.0 });
        assert_eq!(
            TWICE.input(notches.clone()),
            notches,
            "a notch is no length"
        );
        assert_eq!(TWICE.input(Input::PointerLeft), Input::PointerLeft);
        assert_eq!(
            TWICE.on_the_window(Rect::new(63.0, 9.0, 1.5, 16.0)),
            Rect::new(126.0, 18.0, 3.0, 32.0)
        );
    }
}
