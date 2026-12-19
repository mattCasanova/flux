use crate::constants::LINE_SPACING;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Weight {
    Regular,
    Semibold,
}

// The system's interface font. Its size is in pixels: the caller has
// already multiplied points by the screen's scale.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Font {
    pub size: f32,
    pub weight: Weight,
}

impl Font {
    #[must_use]
    pub fn line_height(self) -> f32 {
        (self.size * LINE_SPACING).round()
    }
}

#[cfg(test)]
mod tests {
    use super::{Font, Weight};

    #[test]
    fn a_line_is_a_third_taller_than_its_font_in_whole_pixels() {
        let font = Font {
            size: 13.0,
            weight: Weight::Regular,
        };
        assert_eq!(font.line_height(), 17.0);
        let retina = Font { size: 26.0, ..font };
        assert_eq!(retina.line_height(), 34.0);
    }
}
