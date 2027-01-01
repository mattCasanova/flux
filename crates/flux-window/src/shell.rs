use std::time::Instant;

use winit::application::ApplicationHandler;
use winit::dpi::{LogicalPosition, LogicalSize};
use winit::event::WindowEvent;
use winit::event_loop::{
    ActiveEventLoop, ControlFlow, EventLoop, EventLoopBuilder, EventLoopProxy,
};
use winit::window::{WindowAttributes, WindowId};

use flux_input::Input;
use flux_keys::Action;
use flux_math::{Point, Scale};

use crate::menu::{self, MenuBar};
use crate::{
    App, RunError, StartError, Waker, Window, WindowConfig, option_keys, os_input, screens, window,
};

pub(crate) fn run<A, S>(config: WindowConfig, start: S) -> Result<(), RunError>
where
    A: App,
    S: FnOnce(Window, Waker) -> Result<A, StartError>,
{
    let mut builder = EventLoop::<Sent>::with_user_event();
    without_winits_menu(&mut builder);
    let event_loop = builder
        .build()
        .map_err(|error| RunError::EventLoop(error.to_string()))?;
    event_loop.set_control_flow(sleep_until(None));
    let sends = event_loop.create_proxy();
    let wakes = sends.clone();
    let mut shell = Shell {
        config,
        sends,
        // As a pick: a thread that outlives the loop has nobody to
        // wake.
        waker: Waker::new(move || {
            if wakes.send_event(Sent::Wake).is_err() {
                log::debug!("a wake came after the loop closed");
            }
        }),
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
fn without_winits_menu(builder: &mut EventLoopBuilder<Sent>) {
    use winit::platform::macos::EventLoopBuilderExtMacOS as _;
    builder.with_default_menu(false);
}

#[cfg(not(target_os = "macos"))]
const fn without_winits_menu(_builder: &mut EventLoopBuilder<Sent>) {}

// What reaches the loop from outside its own calls, each sent to it
// so that it wakes and hands it on (`user_event`): a line picked in
// the menu bar, and a wake from another thread.
#[derive(Clone, Copy, Debug)]
enum Sent {
    Pick(Action),
    Wake,
}

struct Shell<A, S> {
    config: WindowConfig,
    sends: EventLoopProxy<Sent>,
    // Kept here and not with the app: a wake that comes with no app
    // to hand it to is still taken.
    waker: Waker,
    start: Option<S>,
    running: Option<Running<A>>,
    // winit's callbacks cannot return an error, so a failure waits here
    // for `run` to return it.
    failure: Option<RunError>,
}

// The scale turns the system's pixels into the points Flux works in.
struct Running<A> {
    app: A,
    // winit says no place of a file dropped: the window is asked it.
    window: Window,
    scale: Scale,
    _menu: MenuBar,
}

fn open<A, S>(
    event_loop: &ActiveEventLoop,
    config: &WindowConfig,
    picks: EventLoopProxy<Sent>,
    waker: Waker,
    start: S,
) -> Result<Running<A>, RunError>
where
    S: FnOnce(Window, Waker) -> Result<A, StartError>,
{
    // First, as in the old Flux: a window with no menu bar has no
    // Quit line.
    let menu = menu::install(&config.menu, move |action| {
        // The loop is gone only when Flux is: nobody is left to act.
        if picks.send_event(Sent::Pick(action)).is_err() {
            log::debug!("a pick of {action:?} came after the loop closed");
        }
    });
    let opens = screens::opens(&screens::there_now(event_loop), config.size, config.place);
    let attributes = option_keys::told(
        under_the_title_bar(placed(
            winit::window::Window::default_attributes()
                .with_title(config.title.clone())
                .with_inner_size(LogicalSize::new(opens.size.width, opens.size.height)),
            opens.place,
        )),
        config.option_as_alt,
    );
    let window = event_loop
        .create_window(attributes)
        .map_err(|error| RunError::Window(error.to_string()))?;
    let scale = window::scale(window.scale_factor());
    let window = Window::new(window);
    let app = start(window.clone(), waker).map_err(RunError::Start)?;
    Ok(Running {
        app,
        window,
        scale,
        _menu: menu,
    })
}

fn placed(attributes: WindowAttributes, place: Option<Point>) -> WindowAttributes {
    match place {
        Some(place) => attributes.with_position(LogicalPosition::new(place.x, place.y)),
        None => attributes,
    }
}

// The system ends Flux with no word of the app's, as at a quit from the
// Dock, a log out or a restart: the app is asked to quit as the close
// button asks it, so what it saves at a quit is saved.
fn last_things<A: App>(app: &mut A) {
    if app.quitting() {
        return;
    }
    log::info!("the system is ending Flux");
    app.input(Input::QuitRequested);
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

impl<A, S> ApplicationHandler<Sent> for Shell<A, S>
where
    A: App,
    S: FnOnce(Window, Waker) -> Result<A, StartError>,
{
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        // winit makes a window only once its loop is running, so the
        // window opens here and not in `run`.
        let Some(start) = self.start.take() else {
            log::debug!("resumed with the window already open");
            return;
        };
        let (picks, waker) = (self.sends.clone(), self.waker.clone());
        match open(event_loop, &self.config, picks, waker, start) {
            Ok(running) => self.running = Some(running),
            Err(error) => {
                self.failure = Some(error);
                event_loop.exit();
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let Some(running) = &mut self.running else {
            warn_of_no_window(&event);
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
                    let window = &running.window;
                    running
                        .app
                        .input(os_input::dropped_at(input, || window.pointer_place()));
                }
            }
        }
        if running.app.quitting() {
            event_loop.exit();
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: Sent) {
        let Some(running) = &mut self.running else {
            log::warn!("{event:?} came with no window open");
            if matches!(event, Sent::Wake) {
                self.waker.taken();
            }
            return;
        };
        match event {
            Sent::Pick(action) => running.app.pick(action),
            Sent::Wake => self.waker.hand_to(&mut running.app),
        }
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
        self.waker.turn_ends();
        event_loop.set_control_flow(sleep_until(running.app.before_sleep()));
    }

    // Where the system ends Flux the process is gone when this returns,
    // and nothing after the loop is run. So the app is dropped here and
    // not with the loop: its drop waits for what it has to write.
    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        let Some(mut running) = self.running.take() else {
            return;
        };
        last_things(&mut running.app);
    }
}

// By its kind only: the event may hold what a person typed, and no
// line of the log does.
fn warn_of_no_window(event: &WindowEvent) {
    log::warn!("{} came with no window open", os_input::kind(event));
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

    use flux_input::Input;
    use flux_keys::Action;
    use flux_math::PixelSize;
    use flux_testlog::{at, logged};
    use log::Level;
    use winit::event::{Ime, WindowEvent};
    use winit::event_loop::ControlFlow;

    use super::{last_things, sleep_until, warn_of_no_window};
    use crate::App;

    // An app that quits when it is asked to, and notes each input.
    #[derive(Default)]
    struct Asked {
        inputs: Vec<Input>,
        quitting: bool,
    }

    impl App for Asked {
        fn resized(&mut self, _size: PixelSize) {}

        fn input(&mut self, input: Input) {
            self.quitting |= input == Input::QuitRequested;
            self.inputs.push(input);
        }

        fn pick(&mut self, _action: Action) {}

        fn woken(&mut self) {}

        fn draw(&mut self) {}

        fn before_sleep(&mut self) -> Option<Instant> {
            None
        }

        fn quitting(&self) -> bool {
            self.quitting
        }
    }

    #[test]
    fn an_app_the_system_ends_is_asked_to_quit_and_the_log_says_so() {
        let mut app = Asked::default();
        let ((), said) = logged(|| last_things(&mut app));
        assert_eq!(app.inputs, [Input::QuitRequested]);
        assert_eq!(at(&said, Level::Info), ["the system is ending Flux"]);
    }

    #[test]
    fn an_app_that_quit_of_its_own_accord_is_asked_nothing_more() {
        let mut app = Asked {
            inputs: Vec::new(),
            quitting: true,
        };
        let ((), said) = logged(|| last_things(&mut app));
        assert_eq!(app.inputs, []);
        assert_eq!(at(&said, Level::Info), [""; 0]);
    }

    #[test]
    fn an_event_with_no_window_open_is_logged_by_its_kind_and_not_by_what_it_holds() {
        const SECRET: &str = "s3cret";
        for (event, kind) in [
            (Ime::Commit(SECRET.to_owned()), "text composed"),
            (
                Ime::Preedit(SECRET.to_owned(), Some((6, 6))),
                "text being composed",
            ),
        ] {
            let ((), lines) = logged(|| warn_of_no_window(&WindowEvent::Ime(event)));
            let said: Vec<&str> = lines.iter().map(|(_, line)| line.as_str()).collect();
            assert_eq!(said.len(), 1, "{said:?}");
            assert!(said.concat().contains(kind), "{said:?}");
            assert!(!said.concat().contains(SECRET), "{said:?}");
        }
    }

    #[test]
    fn the_loop_sleeps_until_the_moment_the_app_names_or_until_an_event() {
        let at = Instant::now() + Duration::from_secs(4);
        assert_eq!(sleep_until(Some(at)), ControlFlow::WaitUntil(at));
        assert_eq!(sleep_until(None), ControlFlow::Wait);
    }
}
