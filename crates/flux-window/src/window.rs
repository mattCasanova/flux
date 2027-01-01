use std::sync::Arc;

use flux_input::PointerShape;
use flux_math::num::f32_from_f64;
use flux_math::{PixelSize, Point, Rect, Scale, Size};
use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, WindowHandle,
};

use crate::constants::BUTTONS_WIDTH;
use crate::os_input::{caret_area, cursor_icon};
use crate::pointer_place;

// Where a window is and how large, for a later start to open it so.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowFrame {
    pub size: Size,
    // From the main screen's corner. None where the system does not say,
    // as Wayland does not.
    pub place: Option<Point>,
}

#[derive(Clone, Debug)]
pub struct Window {
    // Shared: the renderer's surface keeps a clone, so the window outlives it.
    inner: Arc<winit::window::Window>,
}

impl Window {
    pub(crate) fn new(inner: winit::window::Window) -> Self {
        // winit keeps input methods off until asked. With them off
        // a Mac's dead keys join nothing (Option+e then e is no é),
        // and no Chinese, Japanese or Korean can be typed.
        inner.set_ime_allowed(true);
        Self {
            inner: Arc::new(inner),
        }
    }

    pub(crate) fn pointer_place(&self) -> Option<Point> {
        pointer_place::in_window(&self.inner)
    }

    // For the renderer, which draws pixels.
    #[must_use]
    pub fn pixel_size(&self) -> PixelSize {
        pixel_size(self.inner.inner_size())
    }

    #[must_use]
    pub fn size(&self) -> Size {
        let points = self
            .inner
            .inner_size()
            .to_logical::<f64>(self.inner.scale_factor());
        Size::new(f32_from_f64(points.width), f32_from_f64(points.height))
    }

    #[must_use]
    pub fn scale(&self) -> Scale {
        scale(self.inner.scale_factor())
    }

    // None in full screen: the size is the screen's then and not the
    // window's own, and a start that took it would open a window with no
    // edge on the screen to take hold of.
    #[must_use]
    pub fn frame(&self) -> Option<WindowFrame> {
        if self.inner.fullscreen().is_some() {
            return None;
        }
        let place = match self.inner.outer_position() {
            Ok(corner) => {
                let corner = corner.to_logical::<f64>(self.inner.scale_factor());
                Some(Point::new(f32_from_f64(corner.x), f32_from_f64(corner.y)))
            }
            Err(error) => {
                log::debug!("where the window is, is not known: {error}");
                None
            }
        };
        Some(WindowFrame {
            size: self.size(),
            place,
        })
    }

    // In points from the left edge: what Flux draws at the top must
    // start past it.
    #[must_use]
    #[expect(
        clippy::unused_self,
        reason = "a fact of this window: in full screen a Mac hides the buttons, which a later step reads here"
    )]
    pub const fn buttons_width(&self) -> f32 {
        BUTTONS_WIDTH
    }

    pub fn request_redraw(&self) {
        self.inner.request_redraw();
    }

    // In front of the other windows, with the keyboard: what a click
    // on it does, asked for where the system does not do it.
    pub fn come_forward(&self) {
        self.inner.focus_window();
    }

    // What the system calls the window: in its list of windows, and
    // in the title bar where it draws one.
    pub fn set_title(&self, title: &str) {
        self.inner.set_title(title);
    }

    pub fn set_pointer(&self, shape: PointerShape) {
        self.inner.set_cursor(cursor_icon(shape));
    }

    // Where the text being typed is, in points from the window's top
    // left: the system opens an input method's list of candidates
    // beside it, and not over it. On X11 only its corner is used.
    pub fn set_caret_area(&self, area: Rect) {
        let (corner, size) = caret_area(area);
        self.inner.set_ime_cursor_area(corner, size);
    }
}

impl HasWindowHandle for Window {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        self.inner.window_handle()
    }
}

impl HasDisplayHandle for Window {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        self.inner.display_handle()
    }
}

pub(crate) const fn pixel_size(size: winit::dpi::PhysicalSize<u32>) -> PixelSize {
    PixelSize {
        width: size.width,
        height: size.height,
    }
}

pub(crate) const fn scale(factor: f64) -> Scale {
    Scale(f32_from_f64(factor))
}
