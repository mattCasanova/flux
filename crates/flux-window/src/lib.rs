mod constants;
mod menu;
mod os_input;
mod shell;
mod window;

use std::error::Error;
use std::fmt;
use std::time::Instant;

use flux_input::Input;
use flux_keys::{Action, Keymap};
use flux_math::{PixelSize, Size};
pub use window::Window;

#[derive(Clone, Debug, PartialEq)]
pub struct WindowConfig {
    pub title: String,
    pub size: Size,
    pub menu: MenuConfig,
}

// What the menu bar needs that the window does not know: the app's
// name and version, for the lines the system words ("About Flux"),
// and the keymap, so the key beside a line is the one that runs it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuConfig {
    pub app_name: &'static str,
    pub version: &'static str,
    pub keymap: Keymap,
}

pub trait App {
    fn resized(&mut self, size: PixelSize);

    fn input(&mut self, input: Input);

    // A line of the menu bar was picked, by the mouse or by its key.
    fn pick(&mut self, action: Action);

    fn draw(&mut self);

    // Asked each time the loop is about to sleep, the old Flux's way:
    // the app does what the clock has made due, and says when it
    // next wants waking, if at any time. The loop sleeps until then,
    // or until the system sends an event.
    fn before_sleep(&mut self) -> Option<Instant>;

    // Asked after every event: the loop ends after the one that makes
    // it true. Only the app decides, so it can ask first.
    fn quitting(&self) -> bool;
}

pub type StartError = Box<dyn Error + Send + Sync>;

#[derive(Debug)]
pub enum RunError {
    EventLoop(String),
    Window(String),
    Start(StartError),
}

impl fmt::Display for RunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EventLoop(message) => write!(f, "the event loop failed: {message}"),
            Self::Window(message) => write!(f, "the window would not open: {message}"),
            Self::Start(_) => f.write_str("the engine would not start"),
        }
    }
}

impl Error for RunError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::EventLoop(_) | Self::Window(_) => None,
            Self::Start(cause) => Some(cause.as_ref()),
        }
    }
}

// Call from `main`: macOS sends window events to the main thread only.
pub fn run<A, S>(config: WindowConfig, start: S) -> Result<(), RunError>
where
    A: App,
    S: FnOnce(Window) -> Result<A, StartError>,
{
    shell::run(config, start)
}

#[cfg(test)]
mod tests {
    use std::error::Error;

    use super::RunError;

    #[test]
    fn a_start_failure_keeps_the_engines_error_as_its_cause() {
        let error = RunError::Start("no GPU".into());
        assert_eq!(error.to_string(), "the engine would not start");
        let cause = error.source().expect("the cause is kept");
        assert_eq!(cause.to_string(), "no GPU");
    }

    #[test]
    fn a_failure_from_winit_carries_its_message() {
        let error = RunError::Window("no display".to_owned());
        assert_eq!(error.to_string(), "the window would not open: no display");
        assert!(error.source().is_none());
    }
}
