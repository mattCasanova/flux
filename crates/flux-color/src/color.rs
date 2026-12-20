use flux_math::num::{f32_from_u8, nearest_u8};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Color {
    pub const WHITE: Self = Self::new(1.0, 1.0, 1.0, 1.0);
    pub const BLACK: Self = Self::new(0.0, 0.0, 0.0, 1.0);

    #[must_use]
    pub const fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    // 0xRRGGBB; fully opaque.
    #[must_use]
    pub const fn hex(rgb: u32) -> Self {
        let [_, r, g, b] = rgb.to_be_bytes();
        Self::new(channel(r), channel(g), channel(b), 1.0)
    }

    #[must_use]
    pub const fn with_alpha(self, a: f32) -> Self {
        Self { a, ..self }
    }

    // Halfway to another color, and opaque: the old Flux's fainter
    // mark, made from two colors a theme already has.
    #[must_use]
    pub const fn between(self, other: Self) -> Self {
        Self::new(
            f32::midpoint(self.r, other.r),
            f32::midpoint(self.g, other.g),
            f32::midpoint(self.b, other.b),
            1.0,
        )
    }

    // As a theme file writes one: "#rrggbb", or "#rrggbbaa", where the
    // last two digits are how opaque it is. The # may be left out.
    #[must_use]
    pub fn from_hex(text: &str) -> Option<Self> {
        let digits = text.strip_prefix('#').unwrap_or(text);
        // Checked first, so a byte pair never splits a character.
        if !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return None;
        }
        let pair = |at: usize| {
            digits
                .get(at..at + 2)
                .and_then(|two| u8::from_str_radix(two, 16).ok())
                .map(channel)
        };
        let alpha = match digits.len() {
            6 => 1.0,
            8 => pair(6)?,
            _ => return None,
        };
        Some(Self::new(pair(0)?, pair(2)?, pair(4)?, alpha))
    }

    // What `from_hex` reads back: "#rrggbb" when fully opaque.
    #[must_use]
    pub fn to_hex(self) -> String {
        let byte = |value: f32| nearest_u8(value.clamp(0.0, 1.0) * f32_from_u8(u8::MAX));
        let (r, g, b, a) = (byte(self.r), byte(self.g), byte(self.b), byte(self.a));
        if a == u8::MAX {
            format!("#{r:02x}{g:02x}{b:02x}")
        } else {
            format!("#{r:02x}{g:02x}{b:02x}{a:02x}")
        }
    }
}

const fn channel(byte: u8) -> f32 {
    f32_from_u8(byte) / f32_from_u8(u8::MAX)
}

#[cfg(test)]
mod tests {
    use super::Color;

    #[test]
    fn hex_reads_red_green_blue_in_that_order() {
        assert_eq!(Color::hex(0x33_66_99), Color::new(0.2, 0.4, 0.6, 1.0));
        assert_eq!(Color::hex(0xff_00_00), Color::new(1.0, 0.0, 0.0, 1.0));
    }

    #[test]
    fn with_alpha_keeps_the_color_and_changes_how_opaque_it_is() {
        assert_eq!(
            Color::new(0.1, 0.2, 0.3, 1.0).with_alpha(0.18),
            Color::new(0.1, 0.2, 0.3, 0.18)
        );
    }

    #[test]
    fn between_two_colors_is_halfway_on_each_channel_and_opaque() {
        let faint = Color::new(0.0, 0.2, 1.0, 0.5).between(Color::new(1.0, 0.4, 1.0, 0.5));
        assert_eq!(faint, Color::new(0.5, 0.3, 1.0, 1.0));
    }

    #[test]
    fn hex_ignores_bits_above_the_three_channels() {
        assert_eq!(Color::hex(0xff_00_00_00), Color::new(0.0, 0.0, 0.0, 1.0));
    }

    #[test]
    fn a_theme_files_color_is_the_same_as_one_written_in_code() {
        assert_eq!(Color::from_hex("#1a1c2b"), Some(Color::hex(0x1a_1c_2b)));
        assert_eq!(Color::from_hex("7aa2f7"), Some(Color::hex(0x7a_a2_f7)));
    }

    #[test]
    fn eight_digits_end_with_how_opaque_it_is() {
        assert_eq!(
            Color::from_hex("#336699cc"),
            Some(Color::new(0.2, 0.4, 0.6, 0.8))
        );
        assert_eq!(
            Color::from_hex("ff00ff00"),
            Some(Color::new(1.0, 0.0, 1.0, 0.0))
        );
    }

    // Some of these are six or eight bytes long and still no color: the
    // old Flux once panicked slicing inside a character, and once read
    // `+f` as a digit.
    #[test]
    fn anything_but_six_or_eight_hex_digits_is_no_color() {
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
    fn a_color_is_written_as_a_theme_file_writes_it() {
        let cases = [
            (Color::new(0.2, 0.4, 0.6, 1.0), "#336699"),
            (Color::new(0.2, 0.4, 0.6, 0.8), "#336699cc"),
            (Color::new(0.0, 0.0, 0.0, 0.0), "#00000000"),
            // Half way rounds up; what is outside 0 to 1 is held to it.
            (Color::new(2.0, -1.0, 0.5, 1.0), "#ff0080"),
            (Color::new(1.0, 1.0, 1.0, 7.0), "#ffffff"),
        ];
        for (color, written) in cases {
            assert_eq!(color.to_hex(), written, "{color:?}");
        }
        let color = Color::new(0.2, 0.4, 0.6, 0.8);
        assert_eq!(Color::from_hex(&color.to_hex()), Some(color));
    }
}
