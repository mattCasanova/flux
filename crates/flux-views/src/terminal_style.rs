use flux_cells::CursorShape;
use flux_font::Font;

// How the terminal's text is drawn, as the settings say it: one
// value, made once where the settings are read and handed to every
// draw. It is made by `new` and changed by a method for each thing
// the settings say, never field by field, so one thing more to say
// of it (whether a cursor blinks) is a field and a method here,
// and whoever does not set it changes nothing.
//
// It is the views' own type, as `Context` is: the views read it and
// the engine makes it, and nobody else names it. `flux-font` has
// the `Font` it holds, but the renderer names that crate too, and
// is told nothing of how a program's colors are answered.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TerminalStyle {
    font: Font,
    bold_is_bright: bool,
    cursor: CursorShape,
    cursor_blinks: bool,
}

impl TerminalStyle {
    // Text in `font`, and the rest as the settings have it where
    // their file says nothing: bold text in the bright one of its
    // color, and a block for a cursor.
    #[must_use]
    pub const fn new(font: Font) -> Self {
        Self {
            font,
            bold_is_bright: true,
            cursor: CursorShape::Block,
            cursor_blinks: false,
        }
    }

    #[must_use]
    pub const fn with_bold_is_bright(self, bold_is_bright: bool) -> Self {
        Self {
            bold_is_bright,
            ..self
        }
    }

    #[must_use]
    pub const fn with_cursor(self, cursor: CursorShape) -> Self {
        Self { cursor, ..self }
    }

    #[must_use]
    pub const fn with_cursor_blinks(self, cursor_blinks: bool) -> Self {
        Self {
            cursor_blinks,
            ..self
        }
    }

    // The settings' size, weight and style: `[font]`.
    #[must_use]
    pub const fn font(self) -> Font {
        self.font
    }

    // Whether bold text is drawn in the bright one of its color:
    // `[theme] bold_is_bright`.
    #[must_use]
    pub const fn bold_is_bright(self) -> bool {
        self.bold_is_bright
    }

    // The cursor's shape where a program asks for none of its own:
    // `[cursor] style`.
    #[must_use]
    pub const fn cursor(self) -> CursorShape {
        self.cursor
    }

    // Whether the cursor that typing goes to is on and off by turns:
    // `[cursor] blink`. Which half of a turn a draw is in, whoever reads
    // the clock says (`Context::cursor_is_on`).
    #[must_use]
    pub const fn cursor_blinks(self) -> bool {
        self.cursor_blinks
    }
}
