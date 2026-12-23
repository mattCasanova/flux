use flux_font::{Font, Measure};

// Made up, so a test knows every width without a font: each
// character is as wide as half the font's size.
#[derive(Clone, Copy, Debug)]
pub struct HalfItsSize;

impl Measure for HalfItsSize {
    fn width(&self, content: &str, font: Font) -> f32 {
        let count = u16::try_from(content.chars().count()).unwrap_or(u16::MAX);
        f32::from(count) * font.size / 2.0
    }
}
