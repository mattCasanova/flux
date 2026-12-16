//! The terminal's font, as the renderer is asked for it.

/// The font the terminal's grid is drawn in, a character a cell.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TerminalFont<'a> {
    /// The family's name, as the system lists it.
    pub family: &'a str,
    /// The size of the text, in pixels.
    pub size: f32,
    /// The height of a line, as a multiple of `size`.
    pub line_height: f32,
}
