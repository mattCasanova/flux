//! The window and its event loop: the operating system's side of Flux.
//!
//! The engine hands [`run`] the window it wants and a way to build
//! itself around that window. The loop opens the window (winit makes a
//! window only from inside its running loop) and hands it over; the
//! engine owns it from then on. The loop keeps only the engine, and
//! calls it through [`App`]. Nothing the engine sees names the window
//! system: winit lives in this crate and nowhere else. The GPU reaches
//! the window through [`Window`]'s raw handles, the one seam between
//! the two.

mod shell;
mod window;

use std::error::Error;
use std::fmt;

pub use window::{PixelSize, Window};

/// The window to open. Sizes are in points: on a Retina screen the
/// window has twice as many pixels each way.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowConfig {
    /// The title bar's text.
    pub title: String,
    /// Width, in points.
    pub width: u32,
    /// Height, in points.
    pub height: u32,
}

/// What the window's loop calls. The engine implements it.
pub trait App {
    /// The window's size in pixels changed.
    fn resized(&mut self, size: PixelSize);

    /// Draw a frame.
    fn draw(&mut self);
}

/// Why the engine could not build itself, in its own words.
pub type StartError = Box<dyn Error + Send + Sync>;

/// Why the program stopped on a fault.
#[derive(Debug)]
pub enum RunError {
    /// The operating system's event loop would not start, or failed
    /// while running.
    EventLoop(String),
    /// The window would not open.
    Window(String),
    /// The engine would not build itself around the window.
    Start(StartError),
}

impl fmt::Display for RunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EventLoop(message) => write!(f, "the event loop failed: {message}"),
            Self::Window(message) => write!(f, "the window would not open: {message}"),
            Self::Start(error) => write!(f, "the engine would not start: {error}"),
        }
    }
}

impl Error for RunError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::EventLoop(_) | Self::Window(_) => None,
            Self::Start(error) => Some(error.as_ref()),
        }
    }
}

/// Open the window and run its loop until the window is closed.
///
/// `start` is given the open window and builds the app around it; the
/// app owns the window from then on. Call this from `main`, because
/// macOS sends window events to the main thread only.
///
/// # Errors
///
/// When the event loop will not run, the window will not open, or
/// `start` fails.
pub fn run<A, S>(config: WindowConfig, start: S) -> Result<(), RunError>
where
    A: App,
    S: FnOnce(Window) -> Result<A, StartError>,
{
    shell::run(config, start)
}
