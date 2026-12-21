use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Instant;

use flux_color::Color;
use flux_drawlist::DrawList;
use flux_font::{Font, Measure};
use flux_input::PointerShape;
use flux_math::{PixelSize, Scale, Size};

use crate::parts::{Clock, EngineRenderer, EngineWindow};
use crate::saved::Settings;

// Stand-ins for the tests: each does nothing but note what it was
// asked, in a record the test keeps a hold of after handing the
// stand-in over.

// Made up, so the tests need no font: each character is as wide as
// half the font's size.
#[derive(Clone, Copy, Debug)]
pub(crate) struct HalfItsSize;

impl Measure for HalfItsSize {
    fn width(&self, content: &str, font: Font) -> f32 {
        let count = u16::try_from(content.chars().count()).unwrap_or(u16::MAX);
        f32::from(count) * font.size / 2.0
    }
}

#[derive(Debug)]
pub(crate) struct WindowRecord {
    pub(crate) size: Cell<Size>,
    pub(crate) redraws_asked: Cell<usize>,
    pub(crate) pointers_shown: RefCell<Vec<PointerShape>>,
}

#[derive(Debug)]
pub(crate) struct FakeWindow(Rc<WindowRecord>);

impl FakeWindow {
    pub(crate) fn new(size: Size) -> (Self, Rc<WindowRecord>) {
        let record = Rc::new(WindowRecord {
            size: Cell::new(size),
            redraws_asked: Cell::new(0),
            pointers_shown: RefCell::new(Vec::new()),
        });
        (Self(Rc::clone(&record)), record)
    }
}

impl EngineWindow for FakeWindow {
    fn size(&self) -> Size {
        self.0.size.get()
    }

    fn request_redraw(&self) {
        self.0.redraws_asked.set(self.0.redraws_asked.get() + 1);
    }

    fn set_pointer(&self, shape: PointerShape) {
        self.0.pointers_shown.borrow_mut().push(shape);
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Asked {
    Resize(PixelSize),
    EndResize,
    SetScale(Scale),
    Draw { background: Color, list: DrawList },
}

#[derive(Debug)]
pub(crate) struct FakeRenderer(Rc<RefCell<Vec<Asked>>>);

impl FakeRenderer {
    pub(crate) fn new() -> (Self, Rc<RefCell<Vec<Asked>>>) {
        let asked = Rc::new(RefCell::new(Vec::new()));
        (Self(Rc::clone(&asked)), asked)
    }
}

impl Measure for FakeRenderer {
    fn width(&self, content: &str, font: Font) -> f32 {
        HalfItsSize.width(content, font)
    }
}

impl EngineRenderer for FakeRenderer {
    fn resize(&mut self, size: PixelSize) {
        self.0.borrow_mut().push(Asked::Resize(size));
    }

    fn end_resize(&mut self) {
        self.0.borrow_mut().push(Asked::EndResize);
    }

    fn set_scale(&mut self, scale: Scale) {
        self.0.borrow_mut().push(Asked::SetScale(scale));
    }

    fn draw(&mut self, background: Color, list: &DrawList) {
        self.0.borrow_mut().push(Asked::Draw {
            background,
            list: list.clone(),
        });
    }
}

// Says the moment the test last set, and stays there until it sets
// another.
#[derive(Debug)]
pub(crate) struct FakeClock(Rc<Cell<Instant>>);

impl FakeClock {
    pub(crate) fn new() -> (Self, Rc<Cell<Instant>>) {
        let moment = Rc::new(Cell::new(Instant::now()));
        (Self(Rc::clone(&moment)), moment)
    }
}

impl Clock for FakeClock {
    fn now(&self) -> Instant {
        self.0.get()
    }
}

// Notes each width it is asked to save, and saves none.
#[derive(Debug)]
pub(crate) struct FakeSettings(Rc<RefCell<Vec<f32>>>);

impl FakeSettings {
    pub(crate) fn new() -> (Self, Rc<RefCell<Vec<f32>>>) {
        let widths = Rc::new(RefCell::new(Vec::new()));
        (Self(Rc::clone(&widths)), widths)
    }
}

impl Settings for FakeSettings {
    fn save_sidebar_width(&self, width: f32) {
        self.0.borrow_mut().push(width);
    }
}
