mod constants;
mod menu;
mod option_keys;
mod os_input;
mod pointer_place;
mod screens;
mod shell;
mod waker;
mod window;

use std::error::Error;
use std::time::Instant;

use flux_input::Input;
use flux_keys::{Action, Keymap, OptionAsAlt};
use flux_math::{PixelSize, Point, Size};
pub use waker::Waker;
pub use window::{Window, WindowFrame};

#[derive(Clone, Debug, PartialEq)]
pub struct WindowConfig {
    pub title: String,
    pub size: Size,
    // Where its corner goes, in points from the main screen's corner.
    // None, or on no screen there is now: where the system puts it.
    pub place: Option<Point>,
    // Which of a Mac's Option keys are Alt, and type no characters
    // of their own. Elsewhere it changes nothing.
    pub option_as_alt: OptionAsAlt,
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

    // Another thread woke the loop through the `Waker`. It says only
    // that there is something to look at, never what or how much:
    // the wakes sent since the last call are this one call. It comes
    // once in a turn of the loop at most: what a later wake of the
    // same turn was for is the app's to look at in `before_sleep`.
    fn woken(&mut self);

    fn draw(&mut self);

    // Asked each time the loop is about to sleep, the old Flux's way:
    // the app does what the clock has made due, and says when it
    // next wants waking, if at any time. The loop sleeps until then,
    // or until the system sends an event. An app looks here too at
    // what other threads have told it: a wake that came after `woken`
    // in this turn was not handed on.
    fn before_sleep(&mut self) -> Option<Instant>;

    // Asked after every event: the loop ends after the one that makes
    // it true. Only the app decides, so it can ask first.
    fn quitting(&self) -> bool;
}

pub type StartError = Box<dyn Error + Send + Sync>;

#[derive(Debug, thiserror::Error)]
pub enum RunError {
    #[error("the event loop failed: {0}")]
    EventLoop(String),
    #[error("the window would not open: {0}")]
    Window(String),
    #[error("the engine would not start")]
    Start(#[source] StartError),
}

// Call from `main`: macOS sends window events to the main thread only.
// `start` is handed the window, and the `Waker` for whatever threads
// the app starts.
pub fn run<A, S>(config: WindowConfig, start: S) -> Result<(), RunError>
where
    A: App,
    S: FnOnce(Window, Waker) -> Result<A, StartError>,
{
    shell::run(config, start)
}
