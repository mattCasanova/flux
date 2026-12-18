//! Values a hand-edited config may hold that Flux cannot use (a
//! number it cannot draw with, a word that names no choice), and
//! what is kept in their place.

use super::{
    FONT_SIZE, FluxConfig, LINE_HEIGHT, PADDING, SCROLLBACK_MOST, SIDEBAR_WIDTH,
    UI_FONT_SIZE_RANGE, WINDOW_SIDE,
};

impl FluxConfig {
    /// `self` with every number Flux cannot draw with replaced by the
    /// one in `fallback`, and a line for each one replaced.
    ///
    /// A config is hand-edited, and an editor that saves as you type
    /// passes through `0` on the way to `0.9`. A text size of zero, a
    /// negative line height or a width of `nan` would stop the window
    /// drawing, or stop it altogether; none of them is ever taken.
    #[must_use]
    pub fn usable_or(&self, fallback: &Self) -> (Self, Vec<String>) {
        let mut config = self.clone();
        let mut refused = Vec::new();
        config.keep_usable_measures(fallback, &mut refused);
        config.keep_usable_scrollback(fallback, &mut refused);
        config.keep_usable_cursor_style(fallback, &mut refused);
        config.keep_usable_confirm_quit(fallback, &mut refused);
        config.keep_usable_window_size(fallback, &mut refused);
        config.keep_usable_login(fallback, &mut refused);
        (config, refused)
    }

    /// The sizes given as fractions (text, line height, padding, the
    /// sidebar's width): each out of its range is replaced by
    /// `fallback`'s, with a line in `refused`.
    fn keep_usable_measures(&mut self, fallback: &Self, refused: &mut Vec<String>) {
        let mut check = |what: &str, value: &mut f32, kept: f32, (least, most): (f32, f32)| {
            // (`nan` fails both comparisons, so it is refused too.)
            if !(*value >= least && *value <= most) {
                refused.push(format!(
                    "{what} = {value} is not between {least} and {most}; keeping {kept}"
                ));
                *value = kept;
            }
        };
        check(
            "[font] size",
            &mut self.font.size,
            fallback.font.size,
            FONT_SIZE,
        );
        check(
            "[ui] font_size",
            &mut self.ui.font_size,
            fallback.ui.font_size,
            UI_FONT_SIZE_RANGE,
        );
        check(
            "[font] line_height",
            &mut self.font.line_height,
            fallback.font.line_height,
            LINE_HEIGHT,
        );
        check(
            "[window] padding_horizontal",
            &mut self.window.padding_horizontal,
            fallback.window.padding_horizontal,
            PADDING,
        );
        check(
            "[window] padding_vertical",
            &mut self.window.padding_vertical,
            fallback.window.padding_vertical,
            PADDING,
        );
        check(
            "[sidebar] width",
            &mut self.sidebar.width,
            fallback.sidebar.width,
            SIDEBAR_WIDTH,
        );
    }

    /// A scrollback longer than Flux keeps is replaced by
    /// `fallback`'s, with a line in `refused`.
    fn keep_usable_scrollback(&mut self, fallback: &Self, refused: &mut Vec<String>) {
        if self.scrollback.lines > SCROLLBACK_MOST {
            refused.push(format!(
                "[scrollback] lines = {} is more than {SCROLLBACK_MOST}; keeping {}",
                self.scrollback.lines, fallback.scrollback.lines
            ));
            self.scrollback.lines = fallback.scrollback.lines;
        }
    }

    /// A cursor style Flux does not draw is replaced by `fallback`'s,
    /// with a line in `refused`.
    fn keep_usable_cursor_style(&mut self, fallback: &Self, refused: &mut Vec<String>) {
        if !matches!(self.cursor.style.as_str(), "block" | "underline") {
            refused.push(format!(
                "[cursor] style = \"{}\" is neither \"block\" nor \"underline\"; keeping \"{}\"",
                self.cursor.style, fallback.cursor.style
            ));
            self.cursor.style.clone_from(&fallback.cursor.style);
        }
    }

    /// A `[shell] login` that is none of the three things it may say
    /// is replaced by `fallback`'s, with a line in `refused`.
    fn keep_usable_login(&mut self, fallback: &Self, refused: &mut Vec<String>) {
        if self.shell.login_as_written().is_none() {
            refused.push(format!(
                "[shell] login = {} is none of \"auto\", true and false; keeping {}",
                self.shell.login, fallback.shell.login
            ));
            self.shell.login.clone_from(&fallback.shell.login);
        }
    }

    /// A `confirm_quit` that is none of the three words is replaced
    /// by `fallback`'s, with a line in `refused`.
    fn keep_usable_confirm_quit(&mut self, fallback: &Self, refused: &mut Vec<String>) {
        if super::ConfirmQuit::from_name(&self.window.confirm_quit).is_none() {
            refused.push(format!(
                "[window] confirm_quit = \"{}\" is none of \"running\", \"always\", \"never\"; keeping \"{}\"",
                self.window.confirm_quit, fallback.window.confirm_quit
            ));
            self.window
                .confirm_quit
                .clone_from(&fallback.window.confirm_quit);
        }
    }

    /// A window side out of its range is replaced by `fallback`'s,
    /// with a line in `refused`.
    fn keep_usable_window_size(&mut self, fallback: &Self, refused: &mut Vec<String>) {
        let (least, most) = WINDOW_SIDE;
        for (what, value, kept) in [
            (
                "[window] width",
                &mut self.window.width,
                fallback.window.width,
            ),
            (
                "[window] height",
                &mut self.window.height,
                fallback.window.height,
            ),
        ] {
            if *value < least || *value > most {
                refused.push(format!(
                    "{what} = {value} is not between {least} and {most}; keeping {kept}"
                ));
                *value = kept;
            }
        }
    }
}
