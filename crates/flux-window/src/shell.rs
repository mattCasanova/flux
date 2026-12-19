use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::WindowId;

use crate::{App, PixelSize, RunError, StartError, Window, WindowConfig, os_input};

pub(crate) fn run<A, S>(config: WindowConfig, start: S) -> Result<(), RunError>
where
    A: App,
    S: FnOnce(Window) -> Result<A, StartError>,
{
    let event_loop = EventLoop::new().map_err(|error| RunError::EventLoop(error.to_string()))?;
    // Flux draws only when something changes, so the loop sleeps until
    // the system sends an event.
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
    start: Option<S>,
    app: Option<A>,
    // winit's callbacks cannot return an error, so a failure waits here
    // for `run` to return it.
    failure: Option<RunError>,
}

fn open<A, S>(event_loop: &ActiveEventLoop, config: &WindowConfig, start: S) -> Result<A, RunError>
where
    S: FnOnce(Window) -> Result<A, StartError>,
{
    let attributes = winit::window::Window::default_attributes()
        .with_title(config.title.clone())
        .with_inner_size(LogicalSize::new(config.size.width, config.size.height));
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
        // winit makes a window only once its loop is running, so the
        // window opens here and not in `run`.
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
            WindowEvent::Resized(size) => app.resized(PixelSize::from_physical(size)),
            WindowEvent::RedrawRequested => app.draw(),
            other => {
                if let Some(input) = os_input::input(&other) {
                    app.input(input);
                }
            }
        }
        if app.quitting() {
            event_loop.exit();
        }
    }
}
