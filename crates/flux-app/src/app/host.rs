//! The application as the event system.
//!
//! winit calls this. It turns each window event into a call on the
//! product. The product does not implement the event handler, and it
//! does not see a window event.

use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::ActiveEventLoop;
use winit::window::WindowId;

use super::App;
use super::event_loop::Loop;

/// What the operating system calls. It owns the product.
pub(crate) struct Host {
    pub(crate) app: App,
}

impl Host {
    pub(crate) const fn new(app: App) -> Self {
        Self { app }
    }

    /// One event from the window, and what the loop does after it.
    fn on_window_event(&mut self, event: WindowEvent) -> Loop {
        match event {
            // The close button is Quit: see `quit.rs`.
            WindowEvent::CloseRequested => self.app.close_button(),

            WindowEvent::Resized(size) => {
                self.app.handle_resize(size.width, size.height);
            }

            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                self.app.on_scale_factor(scale_factor);
            }

            WindowEvent::Occluded(hidden) => self.app.set_occluded(hidden),

            WindowEvent::RedrawRequested => {
                self.app.handle_redraw();
            }

            WindowEvent::KeyboardInput {
                event,
                is_synthetic: false,
                ..
            } => {
                // Only presses do anything; releases are dropped here.
                if event.state == winit::event::ElementState::Pressed {
                    self.app
                        .handle_keyboard(&super::os_input::key_input(&event));
                }
            }

            WindowEvent::ModifiersChanged(new) => {
                self.app.modifiers = super::os_input::modifiers_from(new.state());
            }

            WindowEvent::MouseWheel { delta, .. } => {
                self.app.on_mouse_wheel(super::os_input::wheel_from(delta));
            }

            WindowEvent::CursorMoved { position, .. } => {
                self.app
                    .on_cursor_moved(super::os_input::place_from(position));
            }

            WindowEvent::CursorLeft { .. } => self.app.on_cursor_left(),

            WindowEvent::Focused(false) => self.app.focus_lost(),
            // What an accessibility client reads is sent again, and the
            // repository in front is read again: a commit may have
            // been made from another program.
            WindowEvent::Focused(true) => self.app.focus_gained(),

            WindowEvent::MouseInput { state, button, .. } => {
                self.app.on_mouse_button(
                    super::os_input::press_from(state),
                    super::os_input::button_from(button),
                );
            }

            WindowEvent::DroppedFile(path) => self.app.on_file_dropped(path),
            // Nothing is lit while a file is held over the window; the
            // log says it came, for when no drop follows.
            WindowEvent::HoveredFile(path) => {
                log::debug!("a file is held over the window: {}", path.display());
            }
            WindowEvent::HoveredFileCancelled => {
                log::debug!("the file held over the window went away");
            }

            _ => {}
        }
        self.app.carry_on_or_exit()
    }
}

impl ApplicationHandler for Host {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.app.view.window.is_some() {
            return;
        }

        if let Err(e) = self.app.initialize(event_loop) {
            log::error!("Failed to initialize: {e}");
            event_loop.exit();
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        if let Some(window) = &self.app.view.window {
            self.app.access.process_event(window, &event);
        }
        self.on_window_event(event).obey(event_loop);
    }

    /// Runs after every batch of events, just before the loop sleeps.
    ///
    /// Two things about a running pane change with no event to say so:
    /// the program the shell just started becomes the foreground (and
    /// can be named), and a program that stays silent turns from
    /// working to waiting. The loop sleeps until the next such moment
    /// and redraws the sidebar when it comes. With nothing running it
    /// just waits.
    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let next = self.app.run_timers(self.app.now());
        event_loop.set_control_flow(match next {
            Some(at) => winit::event_loop::ControlFlow::WaitUntil(at),
            None => winit::event_loop::ControlFlow::Wait,
        });
    }

    /// The loop is ending: the window was closed, the app was quit,
    /// or the last tab went. Save what there is to come back to.
    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        self.app.close_session();
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, _event: ()) {
        self.app.on_wake().obey(event_loop);
    }
}
