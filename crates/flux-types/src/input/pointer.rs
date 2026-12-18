//! A pointer event, as Flux knows it: which button, whether it went
//! down or up, where it is, and how far a wheel moved. The operating
//! system is read at the edge of the app and turned into these.

/// Which button of the pointer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Button {
    /// The left button, or a tap.
    Left,
    /// The right button.
    Right,
    /// The middle button.
    Middle,
    /// Back.
    Back,
    /// Forward.
    Forward,
    /// A button the platform numbered and Flux does not name.
    Other(u16),
}

/// A button went down, or came up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Press {
    /// The button went down.
    Pressed,
    /// The button came up.
    Released,
}

/// Where the pointer is, in physical pixels. Y grows downward.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct Place {
    /// Pixels from the left of the window.
    pub x: f64,
    /// Pixels from the top of the window.
    pub y: f64,
}

impl Place {
    /// The place `x` pixels from the left and `y` from the top.
    #[must_use]
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// How far a wheel or a trackpad moved.
///
/// Positive `y` moves what is on screen downward, as the platform
/// reports it.
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum Wheel {
    /// A notch of a wheel, in lines.
    Lines(f32, f32),
    /// A trackpad, in physical pixels.
    Pixels(Place),
}

/// How the pointer is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PointerShape {
    /// The ordinary arrow.
    Arrow,
    /// A left-right arrow, over a vertical split.
    SplitAcross,
    /// An up-down arrow, over a horizontal split.
    SplitDown,
}
