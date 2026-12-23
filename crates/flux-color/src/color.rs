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
        Self::from_rgb(r, g, b)
    }

    // A byte a channel, as a program names a color; fully opaque.
    #[must_use]
    pub const fn from_rgb(r: u8, g: u8, b: u8) -> Self {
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

    // What `from_rgb` reads back: each channel as its nearest byte.
    // How opaque the color is is left out.
    #[must_use]
    pub const fn to_rgb(self) -> [u8; 3] {
        [byte(self.r), byte(self.g), byte(self.b)]
    }

    // What `from_hex` reads back: "#rrggbb" when fully opaque.
    #[must_use]
    pub fn to_hex(self) -> String {
        let [r, g, b] = self.to_rgb();
        let a = byte(self.a);
        if a == u8::MAX {
            format!("#{r:02x}{g:02x}{b:02x}")
        } else {
            format!("#{r:02x}{g:02x}{b:02x}{a:02x}")
        }
    }
}

const fn byte(channel: f32) -> u8 {
    nearest_u8(channel.clamp(0.0, 1.0) * f32_from_u8(u8::MAX))
}

const fn channel(byte: u8) -> f32 {
    f32_from_u8(byte) / f32_from_u8(u8::MAX)
}
