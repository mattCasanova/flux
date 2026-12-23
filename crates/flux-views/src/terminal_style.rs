use flux_font::Font;

// How the terminal's text is drawn, as the settings say it: one
// value, made once where the settings are read and handed to every
// draw. One thing more to say of it (a cursor's shape, its blink)
// is a field here, and no signature changes.
//
// It is the views' own type, as `Context` is: the views read it and
// the engine makes it, and nobody else names it. `flux-font` has
// the `Font` it holds, but the renderer names that crate too, and
// is told nothing of how a program's colors are answered.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TerminalStyle {
    // The settings' size, weight and style: `[font]`.
    pub font: Font,
    // Whether bold text is drawn in the bright one of its color:
    // `[theme] bold_is_bright`.
    pub bold_is_bright: bool,
}
