use flux_renderer::{DrawList, Rect, Renderer};
use flux_window::{App, Button, Input, PixelPosition, PixelSize, Press, StartError, Window};

use crate::constants::{
    CLEAR_COLOR, MARKER_COLOR, MARKER_PRESSED_COLOR, MARKER_SIZE, PANEL, PANEL_COLOR,
};

pub(crate) struct Engine {
    window: Window,
    renderer: Renderer,
    pointer: Option<PixelPosition>,
    pressing: bool,
}

impl Engine {
    pub(crate) fn start(window: Window) -> Result<Self, StartError> {
        let size = window.pixel_size();
        let renderer = Renderer::new(window.clone(), size.width, size.height)?;
        window.request_redraw();
        Ok(Self {
            window,
            renderer,
            pointer: None,
            pressing: false,
        })
    }

    // Step 6's demo, until the view tree draws the window: a panel, and
    // a square under the pointer that changes color while pressed.
    fn draw_list(&self) -> DrawList {
        let mut list = DrawList::new();
        list.rect(PANEL, PANEL_COLOR);
        if let Some(at) = self.pointer {
            let half = MARKER_SIZE / 2.0;
            let marker = Rect::new(at.x - half, at.y - half, MARKER_SIZE, MARKER_SIZE);
            let color = if self.pressing {
                MARKER_PRESSED_COLOR
            } else {
                MARKER_COLOR
            };
            list.rect(marker, color);
        }
        list
    }
}

impl App for Engine {
    fn resized(&mut self, size: PixelSize) {
        self.renderer.resize(size.width, size.height);
        self.window.request_redraw();
    }

    fn input(&mut self, input: Input) {
        // Only at debug and below: once a shell runs, what is typed
        // includes passwords. Remove before the shell step.
        if matches!(input, Input::PointerMoved(_)) {
            log::trace!("input: {input:?}");
        } else {
            log::debug!("input: {input:?}");
        }
        match input {
            Input::PointerMoved(position) => self.pointer = Some(position),
            Input::PointerLeft => self.pointer = None,
            Input::Button {
                button: Button::Left,
                press,
            } => self.pressing = press == Press::Pressed,
            _ => return,
        }
        self.window.request_redraw();
    }

    fn draw(&mut self) {
        let list = self.draw_list();
        self.renderer.draw(CLEAR_COLOR, &list);
    }
}
