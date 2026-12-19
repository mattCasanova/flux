//! The window and what is drawn in it.

use std::sync::Arc;
use std::time::Instant;

use winit::window::Window;

use super::effect::Effect;
use super::os_input;
use super::{CURSOR_BLINK, Screen};
use flux_config::FluxConfig;
use flux_types::num;

/// The window, the surface it is drawn on, and what the drawing
/// keeps track of from frame to frame.
///
/// The window is dropped before the renderer that draws on it.
pub(crate) struct View {
    /// The window, once created. Only for what truly needs one:
    /// asking for a redraw and running the engine's effects. Size
    /// and scale live in `screen`.
    pub(crate) window: Option<Arc<Window>>,
    /// Size and scale of the drawing surface.
    pub(crate) screen: Screen,
    /// The least width last given the window, in pixels: room for the
    /// panes' fewest columns beside the sidebar.
    pub(crate) least_width: Option<u32>,
    pub(crate) renderer: Option<flux_renderer::Renderer>,
    /// The title bar last handed to the renderer.
    pub(crate) titlebar_drawn: Option<flux_types::TitlebarStrip>,
    /// Text size as changed at runtime (`font_bigger` & co.), in
    /// points. Starts at `[font] size`; not written back to the config.
    pub(crate) font_size: f32,
    /// The window is wholly covered or off screen (the system says
    /// so): nothing in it is animated.
    pub(crate) window_hidden: bool,
    /// A blinking cursor: whether it shows just now, and when it
    /// next turns over. `None` when the cursor does not blink.
    pub(crate) cursor_on: bool,
    pub(crate) cursor_turns_at: Option<Instant>,
    /// Whether the input bars as last drawn show a cursor. Compared
    /// with what belongs there when shell output arrives: a command
    /// starting or finishing changes it with no key pressed.
    pub(crate) bar_cursor_drawn: bool,
    /// How many frames have been asked for, for tests to read: with
    /// no window, asking does nothing else.
    #[cfg(test)]
    pub(crate) redraws_asked: std::cell::Cell<usize>,
    /// The effects the engine has asked the window to run, oldest
    /// first. With no window, this is all that happens.
    #[cfg(test)]
    effects_run: std::cell::RefCell<Vec<Effect>>,
}

impl View {
    /// No window yet; text at the config's size, the cursor shown.
    /// `now` is when a blinking cursor's first turn is counted from.
    pub(crate) fn new(config: &FluxConfig, now: Instant) -> Self {
        Self {
            window: None,
            screen: Screen::default(),
            least_width: None,
            renderer: None,
            titlebar_drawn: None,
            font_size: config.font.size,
            window_hidden: false,
            cursor_on: true,
            cursor_turns_at: config.cursor.blink.then(|| now + CURSOR_BLINK),
            bar_cursor_drawn: false,
            #[cfg(test)]
            redraws_asked: std::cell::Cell::new(0),
            #[cfg(test)]
            effects_run: std::cell::RefCell::new(Vec::new()),
        }
    }

    /// Do what the engine asked. With no window, the ask is kept for
    /// tests and nothing else happens.
    pub(super) fn run(&self, effect: &Effect) {
        #[cfg(test)]
        self.effects_run.borrow_mut().push(effect.clone());
        let Some(window) = &self.window else {
            return;
        };
        match effect {
            Effect::Title(title) => window.set_title(title),
            Effect::Cursor(shape) => window.set_cursor(os_input::cursor_icon(*shape)),
            Effect::Raise => {
                window.set_minimized(false);
                window.focus_window();
            }
            Effect::LeastWidth(width) => {
                // The floor is the width. One pixel is the least
                // height the window will take.
                window.set_min_inner_size(Some(winit::dpi::PhysicalSize::new(*width, 1)));
            }
        }
    }

    /// The effect the engine asked for last.
    #[cfg(test)]
    pub(crate) fn last_effect(&self) -> Option<Effect> {
        self.effects_run.borrow().last().cloned()
    }

    pub(super) fn request_redraw(&self) {
        #[cfg(test)]
        self.redraws_asked
            .set(self.redraws_asked.get().saturating_add(1));
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }

    /// Titlebar strip height in physical pixels.
    pub(crate) fn titlebar_height_px(&self) -> f32 {
        let scale = self.screen.scale;
        crate::app::TITLEBAR_LOGICAL_H * scale
    }

    /// Redraw the titlebar strip (bg + persistent buttons). The toggle
    /// button sits right of the traffic lights (~78 logical px).
    pub(crate) fn update_titlebar(&mut self) {
        let height = self.titlebar_height_px();
        let toggle_x = 78.0 * self.screen.scale;
        self.titlebar_drawn = Some(flux_types::TitlebarStrip { height, toggle_x });
        if let Some(renderer) = &mut self.renderer {
            renderer.set_titlebar(height, toggle_x);
        }
    }

    pub(crate) fn sidebar_rail_px(&self) -> f32 {
        match &self.renderer {
            Some(renderer) => renderer.sidebar_rail_width(),
            None => 0.0,
        }
    }

    /// True when a click lands on the titlebar's panel-toggle button.
    pub(crate) fn sidebar_toggle_at_pixel(&self, x: f64, y: f64) -> bool {
        let Some(renderer) = self.renderer.as_ref() else {
            return false;
        };
        renderer.titlebar_toggle_hit(num::f32_from_f64(x), num::f32_from_f64(y))
    }
}
