use flux_cells::CursorShape;
use flux_config::{Config, CursorStyle, FontStyle, FontWeight};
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

    use super::{face, font, say, scrollback_lines, style};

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
            },
            ..Config::default()
        };
        assert_eq!(
            style(&changed),
            TerminalStyle::new(font(&changed.font))
                .with_bold_is_bright(false)
                .with_cursor(CursorShape::Underline)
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
}
