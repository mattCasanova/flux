use flux_renderer::{DrawList, Rect, Renderer};
use flux_views::{Action, Context, Point, Root, Scale, View};
use flux_window::{App, Button, Input, Modifiers, PixelSize, Press, StartError, Window};

use crate::constants::{BINDINGS, THEME};
use crate::keys;

pub(crate) struct Engine {
    window: Window,
    renderer: Renderer,
    size: PixelSize,
    scale: Scale,
    pointer: Option<Point>,
    modifiers: Modifiers,
    sidebar_shown: bool,
}

impl Engine {
    pub(crate) fn start(window: Window) -> Result<Self, StartError> {
        let size = window.pixel_size();
        let renderer = Renderer::new(window.clone(), size.width, size.height)?;
        let scale = Scale(window.scale());
        window.request_redraw();
        Ok(Self {
            window,
            renderer,
            size,
            scale,
            pointer: None,
            modifiers: Modifiers::default(),
            sidebar_shown: true,
        })
    }

    const fn root(&self) -> Root {
        Root {
            sidebar_shown: self.sidebar_shown,
        }
    }

    const fn context(&self) -> Context<'static> {
        Context {
            theme: &THEME,
            scale: self.scale,
        }
    }

    const fn bounds(&self) -> Rect {
        Rect::new(0.0, 0.0, side(self.size.width), side(self.size.height))
    }

    fn click(&mut self) {
        let Some(at) = self.pointer else {
            return;
        };
        if let Some(action) = self.root().click(self.bounds(), self.context(), at) {
            self.apply(action);
        }
    }

    fn apply(&mut self, action: Action) {
        log::debug!("action: {action:?}");
        match action {
            Action::ToggleSidebar => self.sidebar_shown = !self.sidebar_shown,
        }
        self.window.request_redraw();
    }
}

impl App for Engine {
    // Drawn before returning, not on a later redraw: while a window is
    // dragged to a new size, macOS stretches the last frame shown to
    // fit, and a frame of the old size wobbles.
    fn resized(&mut self, size: PixelSize) {
        self.size = size;
        self.renderer.resize(size.width, size.height);
        self.draw();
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
            Input::Key(key) => {
                if let Some(action) = keys::action_for(BINDINGS, &key, self.modifiers) {
                    self.apply(action);
                }
            }
            Input::Modifiers(modifiers) => self.modifiers = modifiers,
            Input::PointerMoved(position) => {
                self.pointer = Some(Point::new(position.x, position.y));
            }
            Input::PointerLeft => self.pointer = None,
            Input::Button {
                button: Button::Left,
                press: Press::Pressed,
            } => self.click(),
            Input::Scale(scale) => {
                self.scale = Scale(scale);
                self.window.request_redraw();
            }
            Input::Button { .. } | Input::Wheel(_) | Input::FocusGained | Input::FocusLost => {}
        }
    }

    fn draw(&mut self) {
        let mut list = DrawList::new();
        self.root().draw(self.bounds(), self.context(), &mut list);
        self.renderer.draw(THEME.background, &list);
    }
}

#[expect(
    clippy::as_conversions,
    clippy::cast_precision_loss,
    reason = "a window's side is far below 2^24, where an f32 stops counting whole pixels"
)]
const fn side(pixels: u32) -> f32 {
    pixels as f32
}
