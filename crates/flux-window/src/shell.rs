use std::time::Instant;

use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::WindowEvent;
use winit::event_loop::{
    ActiveEventLoop, ControlFlow, EventLoop, EventLoopBuilder, EventLoopProxy,
};
use winit::window::{WindowAttributes, WindowId};

use flux_keys::Action;
use flux_math::Scale;

use crate::menu::{self, MenuBar};
use crate::{App, RunError, StartError, Window, WindowConfig, os_input, window};

pub(crate) fn run<A, S>(config: WindowConfig, start: S) -> Result<(), RunError>
where
    A: App,
    S: FnOnce(Window) -> Result<A, StartError>,
{
    let mut builder = EventLoop::<Action>::with_user_event();
    without_winits_menu(&mut builder);
    let event_loop = builder
        .build()
        .map_err(|error| RunError::EventLoop(error.to_string()))?;
    event_loop.set_control_flow(sleep_until(None));
    let mut shell = Shell {
        config,
        picks: event_loop.create_proxy(),
        start: Some(start),
        running: None,
        failure: None,
    };
    event_loop
        .run_app(&mut shell)
        .map_err(|error| RunError::EventLoop(error.to_string()))?;
    shell.failure.map_or(Ok(()), Err)
}

// winit's stand-in menu would only be replaced by Flux's own, and its
// Quit ends the app without asking.
#[cfg(target_os = "macos")]
fn without_winits_menu(builder: &mut EventLoopBuilder<Action>) {
    use winit::platform::macos::EventLoopBuilderExtMacOS as _;
    builder.with_default_menu(false);
}

#[cfg(not(target_os = "macos"))]
const fn without_winits_menu(_builder: &mut EventLoopBuilder<Action>) {}

struct Shell<A, S> {
    config: WindowConfig,
    // A line picked in the menu bar comes while the loop is not in
    // one of its own calls, so it is sent to the loop, which wakes
    // and hands it on (`user_event`).
    picks: EventLoopProxy<Action>,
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
    _menu: MenuBar,
}

fn open<A, S>(
    event_loop: &ActiveEventLoop,
    config: &WindowConfig,
    picks: EventLoopProxy<Action>,
    start: S,
) -> Result<Running<A>, RunError>
where
    S: FnOnce(Window) -> Result<A, StartError>,
{
    // First, as in the old Flux: a window with no menu bar has no
    // Quit line.
    let menu = menu::install(&config.menu, move |action| {
        // The loop is gone only when Flux is: nobody is left to act.
        if picks.send_event(action).is_err() {
            log::debug!("a pick of {action:?} came after the loop closed");
        }
    });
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
    Ok(Running {
        app,
        scale,
        _menu: menu,
    })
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

impl<A, S> ApplicationHandler<Action> for Shell<A, S>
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
        match open(event_loop, &self.config, self.picks.clone(), start) {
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

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: Action) {
        let Some(running) = &mut self.running else {
            log::warn!("a pick of {event:?} came with no window open");
            return;
        };
        running.app.pick(event);
        if running.app.quitting() {
            event_loop.exit();
        }
    }

    // Also where the loop comes round to once the moment it slept
    // until has come, so what was due then is done here.
    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let Some(running) = &mut self.running else {
            return;
        };
        event_loop.set_control_flow(sleep_until(running.app.before_sleep()));
    }
}

// Flux draws only when something changes, so with nothing on a clock
// the loop sleeps until the system sends an event.
const fn sleep_until(wake: Option<Instant>) -> ControlFlow {
    match wake {
        Some(at) => ControlFlow::WaitUntil(at),
        None => ControlFlow::Wait,
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use winit::event_loop::ControlFlow;

    use super::sleep_until;

    #[test]
    fn the_loop_sleeps_until_the_moment_the_app_names_or_until_an_event() {
        let at = Instant::now() + Duration::from_secs(4);
        assert_eq!(sleep_until(Some(at)), ControlFlow::WaitUntil(at));
        assert_eq!(sleep_until(None), ControlFlow::Wait);
    }
}
