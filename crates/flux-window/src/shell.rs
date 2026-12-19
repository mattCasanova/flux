//! The loop: winit calls this, and this calls the app.

use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::WindowId;

use crate::{App, PixelSize, RunError, StartError, Window, WindowConfig};

pub(crate) fn run<A, S>(config: WindowConfig, start: S) -> Result<(), RunError>
where
    A: App,
    S: FnOnce(Window) -> Result<A, StartError>,
{
    let event_loop = EventLoop::new().map_err(|error| RunError::EventLoop(error.to_string()))?;
    // Nothing moves on its own yet: sleep until the system sends an event.
    event_loop.set_control_flow(ControlFlow::Wait);
    let mut shell = Shell {
        config,
        start: Some(start),
        app: None,
        failure: None,
    };
    event_loop
        .run_app(&mut shell)
        .map_err(|error| RunError::EventLoop(error.to_string()))?;
    shell.failure.map_or(Ok(()), Err)
}

struct Shell<A, S> {
    config: WindowConfig,
    /// How to build the app. Taken when the window opens.
    start: Option<S>,
    /// The app, which owns the window. None until the window opens.
    app: Option<A>,
    /// What stopped the loop early, for `run` to return.
    failure: Option<RunError>,
}

/// Open the window and hand it to `start`, which builds the app.
fn open<A, S>(event_loop: &ActiveEventLoop, config: &WindowConfig, start: S) -> Result<A, RunError>
where
    S: FnOnce(Window) -> Result<A, StartError>,
{
    let attributes = winit::window::Window::default_attributes()
        .with_title(config.title.clone())
        .with_inner_size(LogicalSize::new(config.width, config.height));
    let window = event_loop
        .create_window(attributes)
        .map_err(|error| RunError::Window(error.to_string()))?;
    start(Window::new(window)).map_err(RunError::Start)
}

impl<A, S> ApplicationHandler for Shell<A, S>
where
    A: App,
    S: FnOnce(Window) -> Result<A, StartError>,
{
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        // A desktop resumes once, at launch; a phone resumes each time
        // it comes back, and the window is already open.
        let Some(start) = self.start.take() else {
            log::debug!("resumed with the window already open");
            return;
        };
        match open(event_loop, &self.config, start) {
            Ok(app) => self.app = Some(app),
            Err(error) => {
                self.failure = Some(error);
                event_loop.exit();
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let Some(app) = &mut self.app else {
            log::warn!("a window event came with no window open: {event:?}");
            return;
        };
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => app.resized(PixelSize::from_physical(size)),
            WindowEvent::RedrawRequested => app.draw(),
            // Not read yet: input, focus, and the rest.
            _ => {}
        }
    }
}
