use flux_config::{Config, Footer, Sidebar};
use flux_font::{Font, TerminalFace};
use flux_math::Padding;
use flux_theme::Theme;
use flux_views::TerminalStyle;

use crate::terminal_font;

// What of the settings the router takes while a window runs: the old
// Flux's list, but for the font's family and the line's height, which are
// the renderer's (`FaceNamed`). The rest of the file waits for the next
// start.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Live {
    pub sidebar: Sidebar,
    pub padding: Padding,
    pub terminal: TerminalStyle,
    pub scrollback_lines: usize,
    pub footer: Footer,
}

impl Live {
    #[must_use]
    pub const fn of(config: &Config) -> Self {
        Self {
            sidebar: config.sidebar,
            padding: config.window.padding,
            terminal: terminal_font::style(config),
            scrollback_lines: terminal_font::scrollback_lines(config),
            footer: config.footer,
        }
    }

    // What a window that has these has once the settings file, which said
    // `said`, says `says`. Each setting the file changed is the file's, and
    // each it did not stays as the window has it: a sidebar closed with its
    // key stays closed, and a setting changed in the window and not yet
    // saved is not undone by a read of another.
    #[must_use]
    pub(crate) fn with_what_changed(self, said: Self, says: Self) -> Self {
        let (has, said_font, says_font) = (
            self.terminal.font(),
            said.terminal.font(),
            says.terminal.font(),
        );
        let font = Font {
            face: has.face,
            size: taken(has.size, &said_font.size, says_font.size),
            weight: taken(has.weight, &said_font.weight, says_font.weight),
            slant: taken(has.slant, &said_font.slant, says_font.slant),
        };
        // Shown and as a rail are one setting, the sidebar's form: a
        // sidebar closed with its key is shown again as a rail when the
        // file comes to say a rail.
        let (shown, rail) = taken(
            (self.sidebar.shown, self.sidebar.rail),
            &(said.sidebar.shown, said.sidebar.rail),
            (says.sidebar.shown, says.sidebar.rail),
        );
        Self {
            sidebar: Sidebar {
                shown,
                rail,
                animate: taken(
                    self.sidebar.animate,
                    &said.sidebar.animate,
                    says.sidebar.animate,
                ),
                width: taken(self.sidebar.width, &said.sidebar.width, says.sidebar.width),
            },
            padding: Padding {
                across: taken(
                    self.padding.across,
                    &said.padding.across,
                    says.padding.across,
                ),
                down: taken(self.padding.down, &said.padding.down, says.padding.down),
            },
            terminal: TerminalStyle::new(font)
                .with_bold_is_bright(taken(
                    self.terminal.bold_is_bright(),
                    &said.terminal.bold_is_bright(),
                    says.terminal.bold_is_bright(),
                ))
                .with_cursor(taken(
                    self.terminal.cursor(),
                    &said.terminal.cursor(),
                    says.terminal.cursor(),
                )),
            scrollback_lines: taken(
                self.scrollback_lines,
                &said.scrollback_lines,
                says.scrollback_lines,
            ),
            footer: Footer {
                show: taken(self.footer.show, &said.footer.show, says.footer.show),
            },
        }
    }
}

// One setting: the file's where the file changed it.
fn taken<T: PartialEq>(has: T, said: &T, says: T) -> T {
    if says == *said { has } else { says }
}

// The terminal's font as the settings name it, which is the renderer's to
// load: the router says which it wants, and the engine hands the renderer
// one it has not been told.
#[derive(Clone, Debug, PartialEq)]
pub struct FaceNamed {
    pub family: String,
    // A line's height, as a multiple of the font's size.
    pub line_height: f32,
}

impl FaceNamed {
    #[must_use]
    pub fn of(font: &flux_config::Font) -> Self {
        Self {
            family: font.family.clone(),
            line_height: font.line_height,
        }
    }

    pub(crate) fn asked(&self) -> TerminalFace<'_> {
        TerminalFace {
            family: &self.family,
            line_spacing: self.line_height,
        }
    }

    // As `Live::with_what_changed`.
    pub(crate) fn with_what_changed(&self, said: &Self, says: &Self) -> Self {
        Self {
            family: taken(&self.family, &&said.family, &says.family).clone(),
            line_height: taken(self.line_height, &said.line_height, says.line_height),
        }
    }
}

// What a look at the settings file found, once it had changed.
#[derive(Debug)]
pub enum SettingsRead {
    Taken {
        live: Live,
        // Boxed: a theme is many colors.
        theme: Box<Theme>,
        // What the file says that Flux could not use, each in a few
        // words: the setting has Flux's own value.
        problems: Vec<String>,
        face: FaceNamed,
    },
    // The file cannot be read as settings at all: nothing changes.
    Refused(String),
}

#[cfg(test)]
mod tests {
    use flux_cells::CursorShape;
    use flux_config::Config;
    use flux_font::{Font, Weight};
    use flux_math::Padding;
    use flux_views::TerminalStyle;

    use super::{FaceNamed, Live};

    fn said() -> Live {
        Live::of(&Config::default())
    }

    #[test]
    fn a_setting_the_file_changed_is_the_files_and_the_rest_stays_as_the_window_has_it() {
        let said = said();
        let mut has = said;
        has.sidebar.shown = false;
        has.padding = Padding::new(3.0, 5.0);
        has.scrollback_lines = 7;
        let mut says = said;
        says.padding.down = 9.0;
        says.footer.show = !said.footer.show;
        let font = said.terminal.font();
        says.terminal = TerminalStyle::new(Font {
            weight: Weight::Bold,
            ..font
        })
        .with_bold_is_bright(said.terminal.bold_is_bright())
        .with_cursor(CursorShape::Underline);

        let now = has.with_what_changed(said, says);
        assert!(!now.sidebar.shown, "closed with its key, it stays closed");
        assert_eq!(now.padding, Padding::new(3.0, 9.0));
        assert_eq!(now.scrollback_lines, 7);
        assert_eq!(now.footer, says.footer);
        assert_eq!(now.terminal.cursor(), CursorShape::Underline);
        assert_eq!(now.terminal.font().weight, Weight::Bold);
        assert_eq!(
            now.terminal.bold_is_bright(),
            said.terminal.bold_is_bright()
        );
        assert_eq!(has.with_what_changed(said, said), has, "nothing changed");
    }

    #[test]
    fn a_font_the_file_names_anew_is_wanted_and_one_it_names_again_is_not() {
        let face = |family: &str, line_height| FaceNamed {
            family: family.to_owned(),
            line_height,
        };
        let has = face("Menlo", 1.5);
        let said = face("Courier", 1.2);
        assert_eq!(has.with_what_changed(&said, &said), has);
        assert_eq!(
            has.with_what_changed(&said, &face("Monaco", 1.2)),
            face("Monaco", 1.5)
        );
        assert_eq!(
            has.with_what_changed(&said, &face("Courier", 2.0)),
            face("Menlo", 2.0)
        );
    }
}
