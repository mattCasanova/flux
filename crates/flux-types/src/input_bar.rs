//! One pane's input bar: where it sits, what it shows, and how its
//! characters are painted. The renderer draws it. The app decides
//! the text.

use crate::Color;

/// One pane's input bar, positioned by the app's layout.
#[derive(Debug, Clone, PartialEq)]
pub struct InputBar {
    /// Top-left pixel of the bar: the gap over its top rule.
    pub origin: [f32; 2],
    /// Bar width in pixels (the pane's width).
    pub width: f32,
    /// Editor buffer (may hold `\n`).
    pub text: String,
    /// Cursor `(row, col)` in character coordinates — Some only on the
    /// focused pane's bar. The bar works out the cells: a wide
    /// character before the cursor moves it two.
    pub cursor: Option<(usize, usize)>,
    /// Colors for parts of `text`, by character position (newlines
    /// counted). Empty for one plain color.
    pub paint: Vec<InputPaint>,
    /// The rest of a past command, offered after the cursor: drawn
    /// dim from the end of the cursor's line, a block cursor on its
    /// first character. Not part of `text`, so not painted. As much of
    /// its first line as fits in the bar is drawn, and `…` after that
    /// when it is not all (the bar does not grow for it). Drawn only
    /// with a cursor; the app gives one only with the cursor at the
    /// end of the text.
    pub suggestion: Option<String>,
}

/// How to draw characters `start..end` of an input bar's text.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InputPaint {
    /// Index of the first character painted.
    pub start: usize,
    /// Index one past the last character painted.
    pub end: usize,
    /// `None` keeps the bar's own text color.
    pub color: Option<Color>,
    /// Draw a line under these characters.
    pub underline: bool,
}
