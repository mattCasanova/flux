use flux_cells::{Cell as Written, CellColor, Mark, Underline};
use flux_color::Color;
use flux_drawlist::LineStyle;
use flux_font::{Slant, Weight};
use flux_theme::Theme;

use crate::constants::{BRIGHT_AFTER, DIM_STRENGTH};
use crate::terminal_style::TerminalStyle;
use crate::view::Context;

// How one cell of a terminal is drawn: what a program asked for,
// answered by the theme and the settings. `text` is none where no
// character is drawn (a space, or hidden text), and `background` is
// none where the cell stands on the pane's own. The line under its
// text and the one through it are each in the text's color, and are
// drawn on a space as on a letter: a line runs across the gaps
// between words.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Look {
    pub(crate) text: Option<Color>,
    pub(crate) background: Option<Color>,
    pub(crate) weight: Weight,
    pub(crate) slant: Slant,
    pub(crate) under: Option<(LineStyle, Color)>,
    pub(crate) through: Option<Color>,
}

// What answers: the theme's colors, and the settings' style of the
// terminal's text, which says whether bold text takes the bright
// one of its color and has the font whose weight and slant a cell
// with neither of its own is drawn in. Every rule here is the old
// Flux's (`cell_colors`, `text_color`, `cell_style`). What each of
// the 256 colors is, is the theme's to say.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Looks<'a> {
    theme: &'a Theme,
    style: TerminalStyle,
}

impl<'a> Looks<'a> {
    pub(crate) const fn new(context: Context<'a>) -> Self {
        Self {
            theme: context.theme,
            style: context.terminal,
        }
    }

    pub(crate) fn of(self, cell: Written) -> Look {
        let foreground = self
            .color(self.asked_foreground(cell))
            .unwrap_or_else(|| self.plain(cell));
        let background = self.color(cell.background());
        // Swapped, the text's color is behind the cell even where
        // it is the default one: a status line in `less`, the
        // chosen row of a menu.
        let (ink, behind) = if cell.has(Mark::Inverse) {
            (
                background.unwrap_or(self.theme.background),
                Some(foreground),
            )
        } else {
            (foreground, background)
        };
        let ink = if cell.has(Mark::Dim) {
            dimmed(ink, behind.unwrap_or(self.theme.background))
        } else {
            ink
        };
        let (weight, slant) = self.style(cell);
        Look {
            text: cell.shows_its_character().then_some(ink),
            background: behind,
            weight,
            slant,
            under: cell.underline().map(|kind| (line_style(kind), ink)),
            through: cell.has(Mark::Struck).then_some(ink),
        }
    }

    // One of a line typed at a prompt, which stands out from what it printed.
    // The old Flux's.
    pub(crate) const fn typed(look: Look) -> Look {
        Look {
            weight: Weight::Bold,
            ..look
        }
    }

    // A cell under a block cursor: its character is in the color
    // the theme keeps for text on the cursor (`cursor_text`, the
    // background's unless a theme says otherwise), so it shows on
    // the block. What is behind the cell is left as it is: the
    // block is drawn over it. The old Flux's rule. The lines of its
    // text are text, and take that color with it.
    pub(crate) fn under_a_block(self, look: Look) -> Look {
        let on_it = |_| self.theme.ui.cursor_text;
        Look {
            text: look.text.map(on_it),
            under: look
                .under
                .map(|(style, _)| (style, self.theme.ui.cursor_text)),
            through: look.through.map(on_it),
            ..look
        }
    }

    // Text its program gave no color: the theme's, and where it is
    // bold the theme's color for that (`bold_text`, the text's own
    // unless a theme says otherwise), so a heading stands out by more
    // than its weight. What is typed at a prompt is drawn bold by
    // Flux and is not this.
    const fn plain(self, cell: Written) -> Color {
        if cell.has(Mark::Bold) {
            self.theme.ui.bold_text
        } else {
            self.theme.foreground
        }
    }

    // Bold text in the bright one of its color, where the settings
    // ask for it. Not when it is dim as well: bright and dim pull
    // opposite ways, so such text is bold in its plain color, dimmed.
    const fn asked_foreground(self, cell: Written) -> CellColor {
        if self.style.bold_is_bright() && cell.has(Mark::Bold) && !cell.has(Mark::Dim) {
            brightened(cell.foreground())
        } else {
            cell.foreground()
        }
    }

    // None for the default color, which is one thing for text and
    // another behind it.
    fn color(self, asked: CellColor) -> Option<Color> {
        match asked {
            CellColor::Default => None,
            CellColor::Indexed(index) => Some(self.theme.indexed(index)),
            CellColor::Rgb { red, green, blue } => Some(Color::from_rgb(red, green, blue)),
        }
    }

    // A cell that is bold or italic is drawn as it says, and not as
    // the settings' font is: a program's bold stands out from a
    // screen whose every other letter is italic.
    const fn style(self, cell: Written) -> (Weight, Slant) {
        let (bold, italic) = (cell.has(Mark::Bold), cell.has(Mark::Italic));
        if !bold && !italic {
            return (self.style.font().weight, self.style.font().slant);
        }
        let weight = if bold { Weight::Bold } else { Weight::Regular };
        let slant = if italic {
            Slant::Italic
        } else {
            Slant::Upright
        };
        (weight, slant)
    }
}

const fn line_style(kind: Underline) -> LineStyle {
    match kind {
        Underline::Single => LineStyle::Solid,
        Underline::Curly => LineStyle::Curly,
        Underline::Double => LineStyle::Double,
        Underline::Dotted => LineStyle::Dotted,
        Underline::Dashed => LineStyle::Dashed,
    }
}

// The bright one of the first eight colors. Any other color has
// none.
const fn brightened(asked: CellColor) -> CellColor {
    match asked {
        CellColor::Indexed(number) if number < BRIGHT_AFTER => {
            CellColor::Indexed(number + BRIGHT_AFTER)
        }
        CellColor::Default | CellColor::Indexed(_) | CellColor::Rgb { .. } => asked,
    }
}

// Dim text over what is behind it: its own color weakened toward
// that one. It keeps its own alpha.
fn dimmed(text: Color, behind: Color) -> Color {
    let mixed = |own: f32, other: f32| own * DIM_STRENGTH + other * (1.0 - DIM_STRENGTH);
    Color::new(
        mixed(text.r, behind.r),
        mixed(text.g, behind.g),
        mixed(text.b, behind.b),
        text.a,
    )
}

#[cfg(test)]
mod tests {
    use flux_cells::{Ansi, Cell as Written, CellColor, Mark, Underline};
    use flux_color::Color;
    use flux_drawlist::LineStyle;
    use flux_font::{Font, Slant, Weight};
    use flux_testscene::{TERMINAL_FONT, default_theme};
    use flux_theme::Theme;

    use super::{Look, Looks, dimmed};
    use crate::terminal_style::TerminalStyle;

    const TEXT: Color = Color::from_rgb(250, 250, 250);
    const PAPER: Color = Color::from_rgb(10, 10, 10);
    const RED: CellColor = Ansi::Red.color();
    const ORANGE: CellColor = CellColor::Rgb {
        red: 255,
        green: 128,
        blue: 0,
    };

    // The sixteenth of the theme's colors is told from every other
    // by its red, and from every color of the cube by its blue.
    fn sixteen(number: u8) -> Color {
        Color::from_rgb(number, 0, 77)
    }

    fn theme() -> Theme {
        let mut theme = default_theme();
        theme.foreground = TEXT;
        theme.ui.bold_text = TEXT;
        theme.background = PAPER;
        for (number, color) in (0..).zip(&mut theme.ansi) {
            *color = sixteen(number);
        }
        theme
    }

    fn look(cell: Written, bold_is_bright: bool, font: Font) -> Look {
        let theme = theme();
        Looks {
            theme: &theme,
            style: TerminalStyle::new(font).with_bold_is_bright(bold_is_bright),
        }
        .of(cell)
    }

    fn text(cell: Written) -> Option<Color> {
        look(cell, true, TERMINAL_FONT).text
    }

    fn behind(cell: Written) -> Option<Color> {
        look(cell, true, TERMINAL_FONT).background
    }

    fn close(got: Option<Color>, wanted: Color) -> bool {
        got.is_some_and(|got| {
            [
                got.r - wanted.r,
                got.g - wanted.g,
                got.b - wanted.b,
                got.a - wanted.a,
            ]
            .iter()
            .all(|gap| gap.abs() < 1e-6)
        })
    }

    #[test]
    fn each_kind_of_color_is_the_themes_answer_or_the_color_itself() {
        let kinds = [
            (RED, sixteen(1)),
            (Ansi::Black.color(), sixteen(0)),
            (Ansi::BrightWhite.color(), sixteen(15)),
            (CellColor::Indexed(15), sixteen(15)),
            (CellColor::Indexed(16), Color::BLACK),
            (CellColor::Indexed(196), Color::from_rgb(255, 0, 0)),
            (CellColor::Indexed(255), Color::from_rgb(238, 238, 238)),
            (ORANGE, Color::from_rgb(255, 128, 0)),
        ];
        for (asked, drawn) in kinds {
            assert_eq!(text(Written::new('a').with_foreground(asked)), Some(drawn));
            assert_eq!(
                behind(Written::new('a').with_background(asked)),
                Some(drawn)
            );
        }
        assert_eq!(text(Written::new('a')), Some(TEXT), "the default text");
        assert_eq!(behind(Written::new('a')), None, "the pane's own background");
    }

    // Which color each number is, is the theme's to say, and its
    // tests': here, only that the theme is asked.
    #[test]
    fn every_one_of_the_256_is_the_themes_answer_as_text_and_behind_it() {
        let theme = theme();
        for number in 0..=u8::MAX {
            let asked = CellColor::Indexed(number);
            let drawn = Some(theme.indexed(number));
            assert_eq!(text(Written::new('a').with_foreground(asked)), drawn);
            assert_eq!(behind(Written::new('a').with_background(asked)), drawn);
        }
    }

    #[test]
    fn dim_text_keeps_two_thirds_of_its_color_and_takes_the_rest_from_what_it_stands_on() {
        let on_paper = text(Written::new('a').with_foreground(ORANGE).with(Mark::Dim));
        let mixed = |own: f32, other: f32| own * 0.66 + other * 0.34;
        let paper = 10.0 / 255.0;
        let wanted = Color::new(
            mixed(1.0, paper),
            mixed(128.0 / 255.0, paper),
            mixed(0.0, paper),
            1.0,
        );
        assert!(close(on_paper, wanted), "{on_paper:?}");
        let white = CellColor::Rgb {
            red: 255,
            green: 255,
            blue: 255,
        };
        let on_white = text(
            Written::new('a')
                .with_foreground(ORANGE)
                .with_background(white)
                .with(Mark::Dim),
        );
        let faint = Color::new(1.0, mixed(128.0 / 255.0, 1.0), 0.34, 1.0);
        assert!(close(on_white, faint), "{on_white:?}");
        assert_eq!(
            behind(Written::new('a').with_background(ORANGE).with(Mark::Dim)),
            Some(Color::from_rgb(255, 128, 0)),
            "what is behind it is not dimmed"
        );
    }

    #[test]
    fn swapped_colors_put_the_texts_color_behind_and_the_backgrounds_in_the_text() {
        let plain = Written::new('a').with(Mark::Inverse);
        assert_eq!(text(plain), Some(PAPER));
        assert_eq!(behind(plain), Some(TEXT), "the default text's, drawn");
        let colored = Written::new('a')
            .with_foreground(RED)
            .with_background(ORANGE)
            .with(Mark::Inverse);
        assert_eq!(text(colored), Some(Color::from_rgb(255, 128, 0)));
        assert_eq!(behind(colored), Some(sixteen(1)));
        let half = Written::new('a').with_foreground(RED).with(Mark::Inverse);
        assert_eq!(text(half), Some(PAPER));
        assert_eq!(behind(half), Some(sixteen(1)));
        let dim = text(Written::new('a').with(Mark::Inverse).with(Mark::Dim));
        let mixed = (10.0 / 255.0) * 0.66 + (250.0 / 255.0) * 0.34;
        assert!(
            close(dim, Color::new(mixed, mixed, mixed, 1.0)),
            "dimmed toward the color now behind it: {dim:?}"
        );
    }

    #[test]
    fn hidden_text_and_a_space_show_what_is_behind_them_and_no_character() {
        let hidden = Written::new('a')
            .with_foreground(RED)
            .with_background(ORANGE)
            .with(Mark::Hidden);
        assert_eq!(text(hidden), None);
        assert_eq!(behind(hidden), Some(Color::from_rgb(255, 128, 0)));
        let bar = Written::BLANK.with_background(RED);
        assert_eq!(text(bar), None);
        assert_eq!(behind(bar), Some(sixteen(1)));
        assert_eq!(text(Written::BLANK.with(Mark::Inverse)), None);
        assert_eq!(behind(Written::BLANK.with(Mark::Inverse)), Some(TEXT));
    }

    #[test]
    fn bold_text_in_one_of_the_first_eight_is_drawn_in_its_bright_one_where_the_settings_ask() {
        let bright =
            |asked: CellColor| text(Written::new('a').with_foreground(asked).with(Mark::Bold));
        assert_eq!(bright(RED), Some(sixteen(9)));
        assert_eq!(bright(Ansi::White.color()), Some(sixteen(15)));
        assert_eq!(bright(CellColor::Indexed(1)), Some(sixteen(9)), "by number");
        assert_eq!(bright(CellColor::Indexed(0)), Some(sixteen(8)));
        assert_eq!(bright(CellColor::Indexed(7)), Some(sixteen(15)));
        assert_eq!(bright(Ansi::BrightRed.color()), Some(sixteen(9)));
        assert_eq!(bright(CellColor::Indexed(8)), Some(sixteen(8)), "has none");
        assert_eq!(bright(CellColor::Indexed(16)), Some(Color::BLACK));
        assert_eq!(bright(ORANGE), Some(Color::from_rgb(255, 128, 0)));
        assert_eq!(bright(CellColor::Default), Some(TEXT));
        let plain = text(Written::new('a').with_foreground(RED));
        assert_eq!(plain, Some(sixteen(1)), "text that is not bold");
        let behind_bold = behind(Written::new('a').with_background(RED).with(Mark::Bold));
        assert_eq!(behind_bold, Some(sixteen(1)), "nor what is behind it");
        let swapped = Written::new('a')
            .with_foreground(RED)
            .with(Mark::Bold)
            .with(Mark::Inverse);
        assert_eq!(behind(swapped), Some(sixteen(9)), "bright before the swap");
    }

    // Bright and dim pull opposite ways.
    #[test]
    fn bold_text_that_is_dim_too_or_with_the_setting_off_keeps_its_plain_color() {
        let bold = Written::new('a').with_foreground(RED).with(Mark::Bold);
        let off = look(bold, false, TERMINAL_FONT).text;
        assert_eq!(off, Some(sixteen(1)));
        let dim = text(bold.with(Mark::Dim));
        let paper = 10.0 / 255.0;
        let wanted = Color::new(
            (1.0 / 255.0) * 0.66 + paper * 0.34,
            paper * 0.34,
            (77.0 / 255.0) * 0.66 + paper * 0.34,
            1.0,
        );
        assert!(close(dim, wanted), "plain red, dimmed: {dim:?}");
    }

    #[test]
    fn a_cell_that_is_bold_or_italic_is_drawn_so_and_any_other_as_the_settings_font_is() {
        let fonts = [
            (Weight::Regular, Slant::Upright),
            (Weight::Bold, Slant::Upright),
            (Weight::Regular, Slant::Italic),
            (Weight::Bold, Slant::Italic),
        ];
        for (weight, slant) in fonts {
            let font = Font {
                weight,
                slant,
                ..TERMINAL_FONT
            };
            let style = |cell: Written| {
                let look = look(cell, true, font);
                (look.weight, look.slant)
            };
            let plain = Written::new('a');
            assert_eq!(style(plain), (weight, slant));
            assert_eq!(
                style(plain.with(Mark::Dim).with(Mark::Inverse)),
                (weight, slant)
            );
            assert_eq!(
                style(plain.with(Mark::Bold)),
                (Weight::Bold, Slant::Upright)
            );
            assert_eq!(
                style(plain.with(Mark::Italic)),
                (Weight::Regular, Slant::Italic)
            );
            assert_eq!(
                style(plain.with(Mark::Bold).with(Mark::Italic)),
                (Weight::Bold, Slant::Italic)
            );
        }
    }

    // A line is text: in the color the letters are drawn in, after
    // a swap and a dimming, and under a space or hidden text too,
    // where no letter is drawn.
    #[test]
    fn a_line_under_the_text_or_through_it_is_in_the_color_its_text_is_drawn_in() {
        let of = |cell: Written| look(cell, true, TERMINAL_FONT);
        let plain = of(Written::new('a'));
        assert_eq!((plain.under, plain.through), (None, None));
        for kind in Underline::ALL {
            for cell in [
                Written::new('a'),
                Written::new('a').with_foreground(RED),
                Written::new('a').with_foreground(RED).with(Mark::Inverse),
                Written::new('a').with_foreground(RED).with(Mark::Dim),
                Written::new('a').with_background(ORANGE).with(Mark::Bold),
            ] {
                let lined = of(cell.with_underline(kind).with(Mark::Struck));
                assert_eq!(
                    lined.under.map(|(_, color)| color),
                    lined.text,
                    "{kind:?}, {cell:?}"
                );
                assert_eq!(lined.through, lined.text, "{kind:?}, {cell:?}");
                assert!(lined.text.is_some());
                assert_eq!(lined.background, of(cell).background, "{kind:?}");
            }
        }
        let gap = of(Written::BLANK
            .with_foreground(RED)
            .with_underline(Underline::Single));
        assert_eq!(
            (gap.text, gap.under, gap.through),
            (None, Some((LineStyle::Solid, sixteen(1))), None)
        );
        let struck = of(Written::BLANK.with(Mark::Struck));
        assert_eq!(
            (struck.text, struck.under, struck.through),
            (None, None, Some(TEXT))
        );
        let hidden = of(Written::new('a')
            .with(Mark::Hidden)
            .with_underline(Underline::Curly));
        assert_eq!(
            (hidden.text, hidden.under),
            (None, Some((LineStyle::Curly, TEXT)))
        );
    }

    #[test]
    fn each_kind_of_line_is_drawn_as_its_own() {
        let drawn = |kind| {
            look(Written::new('a').with_underline(kind), true, TERMINAL_FONT)
                .under
                .map(|(style, _)| style)
        };
        assert_eq!(drawn(Underline::Single), Some(LineStyle::Solid));
        assert_eq!(drawn(Underline::Curly), Some(LineStyle::Curly));
        assert_eq!(drawn(Underline::Double), Some(LineStyle::Double));
        assert_eq!(drawn(Underline::Dotted), Some(LineStyle::Dotted));
        assert_eq!(drawn(Underline::Dashed), Some(LineStyle::Dashed));
    }

    // Told from every color a cell can have of its own.
    const BOLD: Color = Color::from_rgb(3, 2, 1);

    // The theme's color for bold text is for text its program gave no
    // color, and for nothing else: not text with a color, not what is
    // behind a cell, not text that is not bold. Its lines take it
    // with it, dim text is dimmed from it, and swapped it is behind
    // the cell as the text's color would be.
    #[test]
    fn bold_text_with_no_color_of_its_own_is_in_the_theme_s_color_for_it() {
        let mut theme = theme();
        theme.ui.bold_text = BOLD;
        let looks = Looks {
            theme: &theme,
            style: TerminalStyle::new(TERMINAL_FONT).with_bold_is_bright(true),
        };
        let bold = Written::new('a').with(Mark::Bold);
        assert_eq!(looks.of(bold).text, Some(BOLD));
        assert_eq!(looks.of(bold).background, None);
        assert_eq!(looks.of(Written::new('a')).text, Some(TEXT), "not bold");
        assert_eq!(
            looks.of(bold.with_foreground(RED)).text,
            Some(sixteen(9)),
            "a color of its own, made bright as the settings ask"
        );
        assert_eq!(
            looks.of(bold.with_background(RED)).background,
            Some(sixteen(1))
        );
        let lined = looks.of(bold.with_underline(Underline::Single).with(Mark::Struck));
        assert_eq!(lined.under, Some((LineStyle::Solid, BOLD)));
        assert_eq!(lined.through, Some(BOLD));
        let swapped = looks.of(bold.with(Mark::Inverse));
        assert_eq!(
            (swapped.text, swapped.background),
            (Some(PAPER), Some(BOLD))
        );
        assert_eq!(
            looks.of(bold.with(Mark::Dim)).text,
            Some(dimmed(BOLD, PAPER))
        );
    }

    // Told from every color a cell can have of its own.
    const ON_THE_CURSOR: Color = Color::from_rgb(1, 2, 3);

    #[test]
    fn under_a_block_a_character_is_in_the_theme_s_cursor_text_and_the_rest_is_as_it_was() {
        let mut theme = theme();
        theme.ui.cursor_text = ON_THE_CURSOR;
        let looks = Looks {
            theme: &theme,
            style: TerminalStyle::new(TERMINAL_FONT),
        };
        let letter = Written::new('a');
        for cell in [
            letter,
            letter.with_foreground(RED).with(Mark::Bold),
            letter.with_background(ORANGE).with(Mark::Italic),
            letter.with(Mark::Dim),
            letter.with(Mark::Inverse),
        ] {
            let look = looks.of(cell);
            assert_eq!(
                looks.under_a_block(look),
                Look {
                    text: Some(ON_THE_CURSOR),
                    ..look
                },
                "{cell:?}"
            );
        }
        let lined = looks.of(letter.with_underline(Underline::Single).with(Mark::Struck));
        assert_eq!(
            looks.under_a_block(lined),
            Look {
                text: Some(ON_THE_CURSOR),
                under: Some((LineStyle::Solid, ON_THE_CURSOR)),
                through: Some(ON_THE_CURSOR),
                ..lined
            }
        );
        for nothing_drawn in [
            Written::BLANK,
            Written::BLANK.with_background(RED),
            letter.with(Mark::Hidden),
        ] {
            let look = looks.of(nothing_drawn);
            assert_eq!(looks.under_a_block(look), look, "{nothing_drawn:?}");
        }
    }
}
