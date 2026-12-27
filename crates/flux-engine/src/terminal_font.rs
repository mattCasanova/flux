use flux_cells::CursorShape;
use flux_config::{Config, CursorStyle, FontStyle, FontWeight, UiWeight};
use flux_font::{Face, Font, Measure, Slant, TerminalFace, Weight};
use flux_math::num::usize_from_u32;
use flux_views::TerminalStyle;

// `[font]` goes two ways. The renderer, which loads fonts, is told
// the family and how far apart the lines are when it is made. The
// rest is the `Font` whoever draws the terminal's text asks for it
// in: the settings' size, weight and style.
pub(crate) fn face(settings: &flux_config::Font) -> TerminalFace<'_> {
    TerminalFace {
        family: &settings.family,
        line_spacing: settings.line_height,
    }
}

// How the terminal's text is drawn, all of it that the settings
// say: that font, what `[theme]` says of a program's colors, and
// the cursor's shape where a program asks for none.
// It is made here, once, and whoever draws or sizes the terminal's
// text reads it from the one value.
pub(crate) const fn style(config: &Config) -> TerminalStyle {
    TerminalStyle::new(font(&config.font))
        .with_bold_is_bright(config.theme.bold_is_bright)
        .with_cursor(match config.cursor.style {
            CursorStyle::Block => CursorShape::Block,
            CursorStyle::Underline => CursorShape::Underline,
        })
        .with_cursor_blinks(config.cursor.blink)
}

// How many lines `[scrollback]` says a pane keeps, as the count a
// terminal is made with: the one place the engine turns the
// settings' number into it.
pub(crate) const fn scrollback_lines(config: &Config) -> usize {
    usize_from_u32(config.scrollback.lines)
}

const fn font(settings: &flux_config::Font) -> Font {
    Font {
        face: Face::Mono,
        size: settings.size,
        weight: match settings.weight {
            FontWeight::Normal => Weight::Regular,
            FontWeight::Bold => Weight::Bold,
        },
        slant: match settings.style {
            FontStyle::Normal => Slant::Upright,
            FontStyle::Italic => Slant::Italic,
        },
    }
}

// How heavy the plain words of Flux's own screens are drawn.
pub(crate) const fn words_weight(settings: UiWeight) -> Weight {
    match settings {
        UiWeight::Normal => Weight::Regular,
        UiWeight::Semibold => Weight::Semibold,
        UiWeight::Bold => Weight::Bold,
    }
}

// `style` and `scrollback_lines` backwards: the settings a window that
// draws its text so runs on, for the settings page, which shows what the
// window has. Each value the settings cannot say is one no setting made.
pub(crate) fn font_settings(font: Font, family: &str, line_height: f32) -> flux_config::Font {
    flux_config::Font {
        family: family.to_owned(),
        size: font.size,
        weight: match font.weight {
            Weight::Regular => FontWeight::Normal,
            Weight::Bold => FontWeight::Bold,
            Weight::Semibold => {
                log::error!(
                    "the terminal's text is semibold, which no setting says: the settings page says it is not bold"
                );
                FontWeight::Normal
            }
        },
        style: match font.slant {
            Slant::Upright => FontStyle::Normal,
            Slant::Italic => FontStyle::Italic,
        },
        line_height,
    }
}

pub(crate) fn cursor_setting(shape: CursorShape) -> CursorStyle {
    match shape {
        CursorShape::Block => CursorStyle::Block,
        CursorShape::Underline => CursorStyle::Underline,
        CursorShape::Bar => {
            log::error!(
                "the terminal's cursor is a bar, which no setting says: the settings page says it is a block"
            );
            CursorStyle::Block
        }
    }
}

pub(crate) fn scrollback_setting(lines: usize) -> u32 {
    u32::try_from(lines).unwrap_or_else(|_| {
        log::error!(
            "a pane keeps {lines} lines, more than a setting can say: the settings page says the most it can"
        );
        u32::MAX
    })
}

// The renderer's own line names the family really used and the cell
// in pixels, when it measures it.
pub(crate) fn say(font: Font, text: &dyn Measure) {
    let cell = text.cell(font.size);
    log::info!(
        "the terminal's font is {} points, {:?}, {:?}: a cell is {} by {} points",
        font.size,
        font.weight,
        font.slant,
        cell.width,
        cell.height,
    );
}

#[cfg(test)]
mod tests {
    use flux_cells::CursorShape;
    use flux_config::{Config, Cursor, CursorStyle, FontStyle, FontWeight, Scrollback};
    use flux_font::{Face, Font, Slant, TerminalFace, Weight};
    use flux_terminal::TerminalSetup;
    use flux_testlog::logged;
    use flux_testscene::{HalfItsSize, TERMINAL_FONT, default_theme};
    use log::Level;

    use flux_views::TerminalStyle;

    use super::{
        cursor_setting, face, font, font_settings, say, scrollback_lines, scrollback_setting, style,
    };

    fn settings(weight: FontWeight, style: FontStyle) -> flux_config::Font {
        flux_config::Font {
            family: "JetBrains Mono".to_owned(),
            size: 11.5,
            weight,
            style,
            line_height: 1.4,
        }
    }

    #[test]
    fn the_renderer_is_told_the_family_and_the_line_height_the_settings_name() {
        let settings = settings(FontWeight::Normal, FontStyle::Normal);
        assert_eq!(
            face(&settings),
            TerminalFace {
                family: "JetBrains Mono",
                line_spacing: 1.4,
            }
        );
    }

    // The one value whoever draws the terminal's text is handed.
    #[test]
    fn the_terminals_style_is_the_settings_font_what_theme_says_of_bold_and_the_cursors_shape() {
        let defaults = Config::default();
        assert_eq!(style(&defaults), TerminalStyle::new(TERMINAL_FONT));
        let changed = Config {
            font: settings(FontWeight::Bold, FontStyle::Italic),
            theme: flux_config::Theme {
                name: None,
                bold_is_bright: false,
            },
            cursor: Cursor {
                style: CursorStyle::Underline,
                blink: true,
            },
            ..Config::default()
        };
        assert_eq!(
            style(&changed),
            TerminalStyle::new(font(&changed.font))
                .with_bold_is_bright(false)
                .with_cursor(CursorShape::Underline)
                .with_cursor_blinks(true)
        );
        assert!((style(&changed).font().size - 11.5).abs() < f32::EPSILON);
    }

    // Where the settings say nothing, a pane keeps as many lines as
    // a terminal keeps where nobody says: so a test that makes a
    // terminal of a palette alone has the default settings'.
    #[test]
    fn the_count_of_lines_is_the_settings_and_a_terminals_own_where_they_say_nothing() {
        assert_eq!(
            scrollback_lines(&Config::default()),
            TerminalSetup::new(default_theme().palette()).scrollback_lines()
        );
        let changed = Config {
            scrollback: Scrollback { lines: 250 },
            ..Config::default()
        };
        assert_eq!(scrollback_lines(&changed), 250);
    }

    #[test]
    fn the_default_settings_give_regular_upright_14_point_text() {
        assert_eq!(
            font(&Config::default().font),
            Font {
                face: Face::Mono,
                size: 14.0,
                weight: Weight::Regular,
                slant: Slant::Upright,
            }
        );
        assert_eq!(
            font(&Config::default().font),
            TERMINAL_FONT,
            "the tests' terminal text is the default settings'"
        );
    }

    #[test]
    fn each_weight_and_style_of_the_settings_is_its_own_look() {
        for (weight, style, drawn, slant) in [
            (
                FontWeight::Normal,
                FontStyle::Normal,
                Weight::Regular,
                Slant::Upright,
            ),
            (
                FontWeight::Bold,
                FontStyle::Normal,
                Weight::Bold,
                Slant::Upright,
            ),
            (
                FontWeight::Normal,
                FontStyle::Italic,
                Weight::Regular,
                Slant::Italic,
            ),
            (
                FontWeight::Bold,
                FontStyle::Italic,
                Weight::Bold,
                Slant::Italic,
            ),
        ] {
            assert_eq!(
                font(&settings(weight, style)),
                Font {
                    face: Face::Mono,
                    size: 11.5,
                    weight: drawn,
                    slant,
                }
            );
        }
    }

    #[test]
    fn the_log_names_the_terminal_s_font_and_its_cell_in_points() {
        let bold_italic = font(&settings(FontWeight::Bold, FontStyle::Italic));
        let ((), lines) = logged(|| say(bold_italic, &HalfItsSize));
        assert_eq!(
            lines,
            [(
                Level::Info,
                "the terminal's font is 11.5 points, Bold, Italic: a cell is 8 by 16 points"
                    .to_owned()
            )]
        );
    }

    // No setting makes any of these, so each is a slip somewhere else: it
    // is said, and the page shows the nearest thing a setting says.
    #[test]
    fn a_semibold_font_is_logged_and_shown_as_not_bold() {
        let semibold = Font {
            weight: Weight::Semibold,
            slant: Slant::Italic,
            ..TERMINAL_FONT
        };
        let (settings, lines) = logged(|| font_settings(semibold, "Menlo", 1.5));
        assert_eq!(
            (settings.weight, settings.style, settings.line_height),
            (FontWeight::Normal, FontStyle::Italic, 1.5)
        );
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert_eq!(lines[0].0, Level::Error);
    }

    #[test]
    fn a_bar_for_a_cursor_is_logged_and_shown_as_a_block() {
        let (style, lines) = logged(|| cursor_setting(CursorShape::Bar));
        assert_eq!(style, CursorStyle::Block);
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert_eq!(lines[0].0, Level::Error);
    }

    #[test]
    fn more_lines_than_a_setting_can_say_are_logged_and_shown_as_the_most() {
        let (most, lines) = logged(|| scrollback_setting(usize::MAX));
        assert_eq!((most, lines.len()), (u32::MAX, 1), "{lines:?}");
        assert_eq!(logged(|| scrollback_setting(10_000)), (10_000, Vec::new()));
    }
}
