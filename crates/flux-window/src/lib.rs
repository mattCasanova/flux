mod input;
mod os_input;
mod shell;
mod window;

use std::error::Error;
use std::fmt;

pub use input::{Button, Input, Key, KeyInput, Modifiers, NamedKey, PixelPosition, Press, Wheel};
pub use window::{PixelSize, PointSize, Window};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowConfig {
    pub title: String,
    pub size: PointSize,
}

pub trait App {
    fn resized(&mut self, size: PixelSize);

    fn input(&mut self, input: Input);

    fn draw(&mut self);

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
