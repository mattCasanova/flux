use std::time::{Instant, SystemTime};

use flux_color::Color;
use flux_config::Config;
use flux_drawlist::DrawList;
use flux_font::{CellPixels, Families, Measure, TerminalFace, Weight};
use flux_input::PointerShape;
use flux_math::{PixelSize, Rect, Scale, Size};
use flux_renderer::Renderer;
use flux_window::{StartError, Window, WindowFrame};

use crate::terminal_font;

// What the engine asks of the window and of the renderer: traits, so
// the engine's own rules are tested with stand-ins that note what
// they were asked, with no window and no GPU.
pub trait EngineWindow {
    fn size(&self) -> Size;
    fn request_redraw(&self);
    fn set_pointer(&self, shape: PointerShape);
    // What the system calls the window, among its windows.
    fn set_title(&self, title: &str);
    // In front of the other windows, with the keyboard.
    fn come_forward(&self);
    // Where the text being typed is, for the system's input methods.
    fn set_caret_area(&self, area: Rect);
    // Where it is and how large, for the next start. None in full
    // screen.
    fn frame(&self) -> Option<WindowFrame>;
    // How much of its top left the system's own buttons cover, in
    // points from the left edge.
    fn buttons_width(&self) -> f32;
}

// It measures text too: the layout a click lands on is the one drawn.
// And it says the terminal's cell in the pixels it draws it with,
// for the one thing outside it and the window that is told pixels:
// a shell's PTY (`Handed`).
pub trait EngineRenderer: Measure + CellPixels {
    fn resize(&mut self, size: PixelSize);
    fn end_resize(&mut self);
    fn set_scale(&mut self, scale: Scale);
    // True where the terminal's text is drawn another way from now on.
    fn set_terminal_face(&mut self, terminal: TerminalFace<'_>) -> bool;
    // The family of Flux's own text, none for the system's. True where
    // that text is another width from now on.
    fn set_interface_family(&mut self, family: &str) -> bool;
    // How heavy the plain words of Flux's own text are. True where that
    // text is another width from now on.
    fn set_interface_weight(&mut self, weight: Weight) -> bool;
    // False where there was no frame to draw into, and nothing was shown.
    fn draw(&mut self, background: Color, list: &DrawList) -> bool;
    // The families installed, for the settings page to offer.
    fn families(&self) -> Families;
}

// What an engine is built on, each a stand-in in a test.
#[derive(Debug)]
pub struct Parts<W, R, C> {
    pub window: W,
    pub renderer: R,
    pub clock: C,
}

// The one thing in Flux that reads the time. Everything else is
// handed a moment, as a view is handed its bounds, so each rule that
// turns on the time is tested with made-up moments, and the engine's
// own with a clock a test sets.
pub trait Clock {
    fn now(&self) -> Instant;
    fn date(&self) -> SystemTime;
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Instant {
        Instant::now()
    }

    fn date(&self) -> SystemTime {
        SystemTime::now()
    }
}

impl EngineWindow for Window {
    fn size(&self) -> Size {
        Self::size(self)
    }

    fn request_redraw(&self) {
        Self::request_redraw(self);
    }

    fn set_pointer(&self, shape: PointerShape) {
        Self::set_pointer(self, shape);
    }

    fn set_title(&self, title: &str) {
        Self::set_title(self, title);
    }

    fn come_forward(&self) {
        Self::come_forward(self);
    }

    fn set_caret_area(&self, area: Rect) {
        Self::set_caret_area(self, area);
    }

    fn frame(&self) -> Option<WindowFrame> {
        Self::frame(self)
    }

    fn buttons_width(&self) -> f32 {
        Self::buttons_width(self)
    }
}

impl EngineRenderer for Renderer {
    fn resize(&mut self, size: PixelSize) {
        Self::resize(self, size);
    }

    fn end_resize(&mut self) {
        Self::end_resize(self);
    }

    fn set_scale(&mut self, scale: Scale) {
        Self::set_scale(self, scale);
    }

    fn set_terminal_face(&mut self, terminal: TerminalFace<'_>) -> bool {
        Self::set_terminal_face(self, terminal)
    }

    fn set_interface_family(&mut self, family: &str) -> bool {
        Self::set_interface_family(self, family)
    }

    fn set_interface_weight(&mut self, weight: Weight) -> bool {
        Self::set_interface_weight(self, weight)
    }

    fn draw(&mut self, background: Color, list: &DrawList) -> bool {
        Self::draw(self, background, list)
    }

    fn families(&self) -> Families {
        Self::families(self)
    }
}

// The real renderer, told all the settings say of the fonts.
pub(crate) fn renderer(window: &Window, config: &Config) -> Result<Renderer, StartError> {
    let mut renderer = Renderer::new(
        window.clone(),
        window.pixel_size(),
        window.scale(),
        terminal_font::face(&config.font),
    )?;
    let _another = renderer.set_interface_family(&config.ui.font_family);
    let _heavier =
        renderer.set_interface_weight(terminal_font::words_weight(config.ui.font_weight));
    terminal_font::say(terminal_font::style(config).font(), &renderer);
    Ok(renderer)
}
