//! Colors the capture tests and the scene pictures both draw with.

use flux_renderer::{FooterLook, HeadingLook};
use flux_types::Color;

/// The bottom row's chips: blue, near white, magenta, green and red.
pub(crate) const FOOTER: FooterLook = FooterLook {
    folder: Color::new(0.48, 0.64, 0.97, 1.0),
    branch: Color::new(0.75, 0.79, 0.96, 1.0),
    count: Color::new(0.73, 0.6, 0.97, 1.0),
    added: Color::new(0.45, 0.85, 0.75, 1.0),
    removed: Color::new(0.97, 0.46, 0.56, 1.0),
};

/// The headings' colors: the bottom row's, the time cyan, a failure
/// red.
pub(crate) const HEADINGS: HeadingLook = HeadingLook {
    chips: FOOTER,
    time: Color::new(0.49, 0.81, 1.0, 1.0),
    failed: Color::new(0.97, 0.46, 0.56, 1.0),
    line: Color::new(0.61, 0.76, 1.0, 0.5),
    dots: Color::new(0.75, 0.79, 0.96, 1.0),
};
