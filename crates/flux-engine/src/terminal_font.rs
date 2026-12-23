use flux_config::{FontStyle, FontWeight};
use flux_font::{Face, Font, Measure, Slant, TerminalFace, Weight};

// `[font]` goes two ways. The renderer, which loads fonts, is told
// the family and how far apart the lines are when it is made. The
// rest is the `Font` whoever draws the terminal's text asks for it
// in: one value, the settings' size, weight and style.
pub(crate) fn face(settings: &flux_config::Font) -> TerminalFace<'_> {
    TerminalFace {
        family: &settings.family,
        line_spacing: settings.line_height,
    }
}

pub(crate) const fn font(settings: &flux_config::Font) -> Font {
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
    use flux_config::{Config, FontStyle, FontWeight};
    use flux_font::{Face, Font, Slant, TerminalFace, Weight};
    use flux_testlog::logged;
    use flux_testscene::{HalfItsSize, TERMINAL_FONT};
    use log::Level;

    use super::{face, font, say};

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
