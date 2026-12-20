use crate::constants::LINE_SPACING;

// A name for a family. The renderer maps it to the font it loads.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Face {
    Ui,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Weight {
    Regular,
    Semibold,
}

// Which face, and how large, in points. A header and a row are one
// face at two sizes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Font {
    pub face: Face,
    pub size: f32,
    pub weight: Weight,
}

// How wide a line of text is, in points. Text is laid out before it
// is drawn, by views that cannot shape it, so they ask through this.
pub trait Measure: std::fmt::Debug {
    fn width(&self, content: &str, font: Font) -> f32;
}

impl Font {
    #[must_use]
    pub fn line_height(self) -> f32 {
        self.size * LINE_SPACING
    }
}

#[cfg(test)]
mod tests {
    use super::{Face, Font, Weight};

    #[test]
    fn a_line_is_three_tenths_taller_than_its_font() {
        let font = Font {
            face: Face::Ui,
            size: 13.0,
            weight: Weight::Regular,
        };
        assert!((font.line_height() - 16.9).abs() < 1e-4);
    }
}
