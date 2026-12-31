use flux_config::{Config, Footer, Sidebar};
use flux_font::{Font, TerminalFace};
use flux_math::Padding;
use flux_theme::Theme;
use flux_views::TerminalStyle;

use crate::camera::Camera;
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
    pub rules: PaneRules,
    // `[session] restore`: the tabs are kept for the next start.
    pub keeps_tabs: bool,
}

// What of the settings a pane's content goes by, besides how its text is
// drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PaneRules {
    // `[input] color`: the line in a pane's box is colored as it is typed.
    pub colors_the_line: bool,
    // `[completion] show_hidden`: Tab offers names that start with a dot
    // before the dot is typed.
    pub offers_hidden: bool,
    // `[terminal] osc52_write`: a program in a pane may put text on the
    // clipboard.
    pub programs_copy: bool,
}

// As `Live::with_what_changed`, of how the terminal's text is drawn.
fn style_with_what_changed(
    has: TerminalStyle,
    said: TerminalStyle,
    says: TerminalStyle,
) -> TerminalStyle {
    let (font, said_font, says_font) = (has.font(), said.font(), says.font());
    let font = Font {
        face: font.face,
        size: taken(font.size, &said_font.size, says_font.size),
        weight: taken(font.weight, &said_font.weight, says_font.weight),
        slant: taken(font.slant, &said_font.slant, says_font.slant),
    };
    TerminalStyle::new(font)
        .with_bold_is_bright(taken(
            has.bold_is_bright(),
            &said.bold_is_bright(),
            says.bold_is_bright(),
        ))
        .with_cursor(taken(has.cursor(), &said.cursor(), says.cursor()))
        .with_cursor_blinks(taken(
            has.cursor_blinks(),
            &said.cursor_blinks(),
            says.cursor_blinks(),
        ))
}

impl PaneRules {
    #[must_use]
    pub const fn of(config: &Config) -> Self {
        Self {
            colors_the_line: config.input.color,
            offers_hidden: config.completion.show_hidden,
            programs_copy: config.terminal.osc52_write,
        }
    }

    // As `Live::with_what_changed`, of these.
    fn with_what_changed(self, said: Self, says: Self) -> Self {
        Self {
            colors_the_line: taken(
                self.colors_the_line,
                &said.colors_the_line,
                says.colors_the_line,
            ),
            offers_hidden: taken(self.offers_hidden, &said.offers_hidden, says.offers_hidden),
            programs_copy: taken(self.programs_copy, &said.programs_copy, says.programs_copy),
        }
    }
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
            rules: PaneRules::of(config),
            keeps_tabs: config.session.restore,
        }
    }

    // `of` backwards: what a window that has these runs on, as the settings
    // file would say it, for the settings page. What a window does not take
    // as it runs is Flux's own value, and no row of the page shows it.
    #[must_use]
    pub(crate) fn settings(self, face: &FaceNamed) -> Config {
        let own = Config::default();
        Config {
            font: terminal_font::font_settings(
                self.terminal.font(),
                &face.family,
                face.line_height,
            ),
            window: flux_config::Window {
                padding: self.padding,
                ..own.window
            },
            sidebar: self.sidebar,
            theme: flux_config::Theme {
                bold_is_bright: self.terminal.bold_is_bright(),
                ..own.theme
            },
            cursor: flux_config::Cursor {
                style: terminal_font::cursor_setting(self.terminal.cursor()),
                blink: self.terminal.cursor_blinks(),
            },
            terminal: flux_config::Terminal {
                osc52_write: self.rules.programs_copy,
                ..own.terminal
            },
            scrollback: flux_config::Scrollback {
                lines: terminal_font::scrollback_setting(self.scrollback_lines),
            },
            footer: self.footer,
            ui: face.interface.clone(),
            input: flux_config::Input {
                color: self.rules.colors_the_line,
            },
            completion: flux_config::Completion {
                show_hidden: self.rules.offers_hidden,
            },
            session: flux_config::Session {
                restore: self.keeps_tabs,
            },
            shell: own.shell,
            keys: own.keys,
        }
    }

    // What a window that has these has once the settings file, which said
    // `said`, says `says`. Each setting the file changed is the file's, and
    // each it did not stays as the window has it: a sidebar closed with its
    // key stays closed, and a setting changed in the window and not yet
    // saved is not undone by a read of another.
    #[must_use]
    pub(crate) fn with_what_changed(self, said: Self, says: Self) -> Self {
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
            terminal: style_with_what_changed(self.terminal, said.terminal, says.terminal),
            scrollback_lines: taken(
                self.scrollback_lines,
                &said.scrollback_lines,
                says.scrollback_lines,
            ),
            footer: Footer {
                show: taken(self.footer.show, &said.footer.show, says.footer.show),
                muted: taken(self.footer.muted, &said.footer.muted, says.footer.muted),
            },
            rules: self.rules.with_what_changed(said.rules, says.rules),
            keeps_tabs: taken(self.keeps_tabs, &said.keeps_tabs, says.keeps_tabs),
        }
    }
}

// One setting: the file's where the file changed it.
fn taken<T: PartialEq>(has: T, said: &T, says: T) -> T {
    if says == *said { has } else { says }
}

// What of the settings is the engine's to put in place and not the
// router's: the router says what it wants, and the engine acts on what
// it has not yet. The terminal's font as the settings name it, which is
// the renderer's to load. And the text of Flux's own screens: its family
// is the renderer's too, and its size says how large all Flux shows is
// drawn, which is the engine's camera's (`camera.rs`).
#[derive(Clone, Debug, PartialEq)]
pub struct FaceNamed {
    pub family: String,
    // A line's height, as a multiple of the font's size.
    pub line_height: f32,
    pub interface: flux_config::Ui,
}

impl FaceNamed {
    #[must_use]
    pub fn of(config: &Config) -> Self {
        Self {
            family: config.font.family.clone(),
            line_height: config.font.line_height,
            interface: config.ui.clone(),
        }
    }

    #[must_use]
    pub fn camera(&self) -> Camera {
        Camera::new(self.interface.zoom())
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
            interface: flux_config::Ui {
                font_size: taken(
                    self.interface.font_size,
                    &said.interface.font_size,
                    says.interface.font_size,
                ),
                font_family: taken(
                    &self.interface.font_family,
                    &&said.interface.font_family,
                    &says.interface.font_family,
                )
                .clone(),
                font_weight: taken(
                    self.interface.font_weight,
                    &said.interface.font_weight,
                    says.interface.font_weight,
                ),
                all_fonts: taken(
                    self.interface.all_fonts,
                    &said.interface.all_fonts,
                    says.interface.all_fonts,
                ),
            },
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
        // As the file names it. None is Flux's own.
        theme_named: Option<String>,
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

    use super::{FaceNamed, Live, PaneRules};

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
            ..FaceNamed::of(&Config::default())
        };
        let has = face("Menlo", 1.5);
        let said = face("Courier", 1.2);
        assert_eq!(has.with_what_changed(&said, &said), has);
        assert_eq!(
            has.with_what_changed(&said, &face("Monaco", 1.2)),
            face("Monaco", 1.5)
        );
        let sized = |font_size| FaceNamed {
            interface: flux_config::Ui {
                font_size,
                font_family: String::new(),
                font_weight: flux_config::UiWeight::Normal,
                all_fonts: false,
            },
            ..face("Menlo", 1.5)
        };
        assert_eq!(
            sized(16.0).with_what_changed(&sized(13.0), &sized(13.0)),
            sized(16.0)
        );
        assert_eq!(
            sized(16.0).with_what_changed(&sized(13.0), &sized(11.0)),
            sized(11.0)
        );
        assert_eq!(
            has.with_what_changed(&said, &face("Courier", 2.0)),
            face("Menlo", 2.0)
        );
    }

    // The settings page shows these and works from them, so nothing a
    // window takes as it runs may be lost on the way there and back.
    #[test]
    fn the_settings_of_what_a_window_has_say_all_of_it() {
        let has = Live {
            sidebar: flux_config::Sidebar {
                shown: false,
                rail: true,
                animate: false,
                width: 311.0,
            },
            padding: Padding::new(3.0, 5.0),
            terminal: TerminalStyle::new(Font {
                size: 17.5,
                weight: Weight::Bold,
                slant: flux_font::Slant::Italic,
                ..said().terminal.font()
            })
            .with_bold_is_bright(!said().terminal.bold_is_bright())
            .with_cursor(CursorShape::Underline),
            scrollback_lines: 7,
            footer: flux_config::Footer {
                show: !said().footer.show,
                muted: !said().footer.muted,
            },
            rules: PaneRules {
                colors_the_line: !said().rules.colors_the_line,
                offers_hidden: !said().rules.offers_hidden,
                programs_copy: !said().rules.programs_copy,
            },
            keeps_tabs: !said().keeps_tabs,
        };
        let face = FaceNamed {
            family: "Menlo".to_owned(),
            line_height: 1.55,
            interface: flux_config::Ui {
                font_size: 16.0,
                font_family: "Helvetica".to_owned(),
                font_weight: flux_config::UiWeight::Semibold,
                all_fonts: true,
            },
        };
        let settings = has.settings(&face);
        assert_eq!(Live::of(&settings), has);
        assert_eq!(FaceNamed::of(&settings), face);
    }
}
