//! A color as four channels, each from 0 to 1.

use crate::num;

/// Platform-agnostic RGBA color.
/// All color values are 0.0 to 1.0.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct Color {
    /// Red, 0.0 to 1.0.
    pub r: f32,
    /// Green, 0.0 to 1.0.
    pub g: f32,
    /// Blue, 0.0 to 1.0.
    pub b: f32,
    /// Alpha, 0.0 (clear) to 1.0 (opaque).
    pub a: f32,
}

impl Color {
    /// Create a color from 0.0-1.0 float values.
    #[must_use]
    pub const fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    /// Create a color from 0-255 integer values.
    #[must_use]
    pub fn from_rgb(r: u8, g: u8, b: u8) -> Self {
        Self {
            r: f32::from(r) / 255.0,
            g: f32::from(g) / 255.0,
            b: f32::from(b) / 255.0,
            a: 1.0,
        }
    }

    /// Parse a hex color string like "#7aa2f7" or "#7aa2f7ff".
    /// Anything else is `None`: other lengths, signs, and any
    /// character that is not a hex digit.
    #[must_use]
    pub fn from_hex(hex: &str) -> Option<Self> {
        let hex = hex.strip_prefix('#').unwrap_or(hex);
        if !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return None;
        }
        let pair = |at: usize| u8::from_str_radix(hex.get(at..at + 2)?, 16).ok();
        match hex.len() {
            6 => Some(Self::from_rgb(pair(0)?, pair(2)?, pair(4)?)),
            8 => Some(Self::new(
                f32::from(pair(0)?) / 255.0,
                f32::from(pair(2)?) / 255.0,
                f32::from(pair(4)?) / 255.0,
                f32::from(pair(6)?) / 255.0,
            )),
            _ => None,
        }
    }

    /// The color as a theme file spells it: `#rrggbb`, or `#rrggbbaa`
    /// when it is not fully opaque. `from_hex` reads it back.
    #[must_use]
    pub fn to_hex(self) -> String {
        let byte = |v: f32| num::u8_from_f32((v.clamp(0.0, 1.0) * 255.0).round());
        let (r, g, b, a) = (byte(self.r), byte(self.g), byte(self.b), byte(self.a));
        if a == 255 {
            format!("#{r:02x}{g:02x}{b:02x}")
        } else {
            format!("#{r:02x}{g:02x}{b:02x}{a:02x}")
        }
    }
}

impl Default for Color {
    fn default() -> Self {
        Self::new(1.0, 1.0, 1.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::Color;

    #[test]
    fn from_hex_takes_six_or_eight_hex_digits_and_nothing_else() {
        assert_eq!(Color::from_hex("#ff0000"), Some(Color::from_rgb(255, 0, 0)));
        assert_eq!(Color::from_hex("00ff00"), Some(Color::from_rgb(0, 255, 0)));
        assert_eq!(Color::from_hex("#0000ff80").map(|c| c.a > 0.5), Some(true));
        // Six and eight bytes long, but not hex digits. Some used to
        // panic (a slice inside a character); `+f` used to parse.
        for bad in [
            "a\u{e9}123",
            "ab\u{20ac}123",
            "#+f+f+f",
            "#12",
            "tomato",
            "",
            "#",
            "#gggggg",
        ] {
            assert_eq!(Color::from_hex(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn a_color_from_bytes_is_each_byte_over_255() {
        let cases = [
            (
                Color::from_rgb(51, 102, 153),
                Color::new(0.2, 0.4, 0.6, 1.0),
            ),
            (Color::from_rgb(255, 0, 255), Color::new(1.0, 0.0, 1.0, 1.0)),
        ];
        for (got, want) in cases {
            assert_eq!(got, want);
        }
        // Eight digits: the last pair is how opaque it is.
        assert_eq!(
            Color::from_hex("#336699cc"),
            Some(Color::new(0.2, 0.4, 0.6, 0.8))
        );
        assert_eq!(
            Color::from_hex("ff00ff00"),
            Some(Color::new(1.0, 0.0, 1.0, 0.0))
        );
    }

    #[test]
    fn a_color_is_spelled_as_a_theme_file_spells_it() {
        let cases = [
            (Color::new(0.2, 0.4, 0.6, 1.0), "#336699"),
            (Color::new(0.2, 0.4, 0.6, 0.8), "#336699cc"),
            (Color::new(0.0, 0.0, 0.0, 0.0), "#00000000"),
            // Half way rounds up; what is outside 0 to 1 is held to it.
            (Color::new(2.0, -1.0, 0.5, 1.0), "#ff0080"),
            (Color::new(1.0, 1.0, 1.0, 7.0), "#ffffff"),
        ];
        for (color, want) in cases {
            assert_eq!(color.to_hex(), want, "{color:?}");
        }
        // And `from_hex` reads back what `to_hex` wrote.
        let color = Color::new(0.2, 0.4, 0.6, 0.8);
        assert_eq!(Color::from_hex(&color.to_hex()), Some(color));
    }
}
