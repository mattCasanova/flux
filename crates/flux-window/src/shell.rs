use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{WindowAttributes, WindowId};

use flux_math::Scale;

use crate::{App, RunError, StartError, Window, WindowConfig, os_input, window};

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
        running: None,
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
    running: Option<Running<A>>,
    // winit's callbacks cannot return an error, so a failure waits here
    // for `run` to return it.
    failure: Option<RunError>,
}

// The scale turns the system's pixels into the points Flux works in.
struct Running<A> {
    app: A,
    scale: Scale,
}

fn open<A, S>(
    event_loop: &ActiveEventLoop,
    config: &WindowConfig,
    start: S,
) -> Result<Running<A>, RunError>
where
    S: FnOnce(Window) -> Result<A, StartError>,
{
    let attributes = under_the_title_bar(
        winit::window::Window::default_attributes()
            .with_title(config.title.clone())
            .with_inner_size(LogicalSize::new(config.size.width, config.size.height)),
    );
    let window = event_loop
        .create_window(attributes)
        .map_err(|error| RunError::Window(error.to_string()))?;
    let scale = window::scale(window.scale_factor());
    let app = start(Window::new(window)).map_err(RunError::Start)?;
    Ok(Running { app, scale })
}

// The old Flux's: what Flux draws reaches the window's top, under a
// title bar that shows only its three buttons, and Flux draws its own
// strip there. The title still names the window in Mission Control.
#[cfg(target_os = "macos")]
fn under_the_title_bar(attributes: WindowAttributes) -> WindowAttributes {
    use winit::platform::macos::WindowAttributesExtMacOS as _;
    attributes
        .with_titlebar_transparent(true)
        .with_fullsize_content_view(true)
        .with_title_hidden(true)
}

#[cfg(not(target_os = "macos"))]
const fn under_the_title_bar(attributes: WindowAttributes) -> WindowAttributes {
    attributes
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
            Ok(running) => self.running = Some(running),
            Err(error) => {
                self.failure = Some(error);
                event_loop.exit();
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let Some(running) = &mut self.running else {
            log::warn!("a window event came with no window open: {event:?}");
            return;
        };
        match event {
            WindowEvent::Resized(size) => running.app.resized(window::pixel_size(size)),
            WindowEvent::RedrawRequested => running.app.draw(),
            other => {
                if let WindowEvent::ScaleFactorChanged { scale_factor, .. } = &other {
                    running.scale = window::scale(*scale_factor);
                }
                if let Some(input) = os_input::input(&other, running.scale) {
                    running.app.input(input);
                }
            }
        }
        if running.app.quitting() {
            event_loop.exit();
        }
    }
}
